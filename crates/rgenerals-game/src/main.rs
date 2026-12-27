mod audio;
mod beacon;
mod camera;
mod campaign;
mod cinematic;
mod credits;
mod cursor;
mod decal;
mod display;
mod draw_state;
mod eva;
mod ghost;
mod ingame;
mod input;
#[cfg(test)]
mod inventory;
mod light;
mod listbox;
mod log;
mod look_at;
mod meta;
mod mixer;
mod model;
mod movie;
mod netui;
mod observer;
mod particles;
mod perf;
mod persist;
mod playback;
mod presentation;
mod prop;
mod radar;
mod render;
mod rifle;
mod road;
mod saveload;
mod scene;
mod scorch;
mod script_camera;
mod shadow;
mod shell;
mod snow;
mod sounds;
mod sway;
mod terrain;
mod terrain_decal;
mod text;
mod tracks;
mod transition;
mod tree;
mod ui_art;
mod water;
mod waves;

use clap::Parser;
use playback::Playback;
use render::Renderer;
use scene::Action;
use std::{
    error::Error,
    path::PathBuf,
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalSize, PhysicalSize},
    event::{ElementState, MouseButton, MouseScrollDelta, StartCause, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{CursorGrabMode, Window, WindowId},
};

#[derive(Parser)]
#[command(
    about = "Live game client: the game shell, or a scenario's map and units over the shared simulation"
)]
struct Args {
    /// Scenario with a map, played at once (the original's `-file`); without one the
    /// game client opens the game shell's main menu. Scenarios without a map are
    /// headless-only (`rgenerals-cli sim run`).
    scenario: Option<PathBuf>,
    #[arg(long, help = "Start paused for single stepping")]
    paused: bool,
    #[arg(
        long,
        help = "Session scenario the game client keeps rewriting with this session",
        default_value = "artifacts/sessions/session.json"
    )]
    export: PathBuf,
    /// Mod folder of BIG files, or one BIG file, mounted over the game data (`-mod`).
    #[arg(long = "mod")]
    mod_path: Option<PathBuf>,
}
struct App<'a> {
    player: Playback,
    audio: audio::Audio<'a>,
    triggers: sounds::Triggers,
    terrain: terrain::View,
    cursors: cursor::Bank,
    /// Buttons held over the world (left, right, middle).
    dragging: [bool; 3],
    /// LookAtTranslator's scrolling and middle button rotation.
    look_at: look_at::LookAt,
    mode: input::Mode,
    /// `InGameUI::getInputEnabled` last UI frame, for doDisableInput's edge.
    input_was_disabled: bool,
    /// `Mouse::setVisibility(false)` is in effect.
    cursor_hidden: bool,
    generals: bool,
    options: Option<scene::Options>,
    /// The applied mouse mode check boxes (`TheGlobalData`'s options).
    controls: scene::Controls,
    /// The saved display options and the GlobalData settings they give.
    display: display::Display,
    display_settings: display::Settings,
    /// QuitMenu.wnd is up (the skirmish game pauses under it).
    quit: bool,
    /// Diplomacy.wnd is up.
    diplomacy: bool,
    /// A network game's chat line, disconnect screen and CRC mismatch window.
    net: netui::NetUi,
    /// ListboxSolo's scroll and the rows it last scrolled to.
    solo: listbox::Scroll,
    solo_rows: usize,
    /// The game is over (QuitMenu's Exit, or MSG_CLEAR_GAME_DATA after the
    /// end-of-game window): the host shows the score screen next.
    exit: bool,
    /// The quit menu's transitions (QuitFull, QuitFullBack) at the shell's 30 frames a
    /// second, and the reversed menu still drawing while QuitFullBack plays.
    transitions: transition::Handler,
    windows: transition::Windows,
    transition_credit: f32,
    quit_closing: bool,
    /// The quit menu's confirmation box (QuitMessageBoxYesNo for Exit,
    /// MessageBoxYesNo for Restart) and the action its Yes takes.
    confirm: Option<(scene::MessageBox, Action)>,
    /// The scripts' SPEECH_PLAY requests already played.
    speech: usize,
    /// The scripts' PLAY_SOUND_EFFECT requests and volume overrides already applied.
    script_sounds: usize,
    script_sounds_at: usize,
    script_sounds_named: usize,
    sound_suspends: usize,
    audio_removals: usize,
    /// The audio paused with the game (`setGamePaused`'s pauseAudio): whether the
    /// music was paused too.
    audio_paused: Option<bool>,
    /// The script camera requests handled, the move in progress and the logic tick it
    /// last advanced on.
    script_camera: script_camera::State,
    /// Video.ini's movies, loaded at the first script movie.
    movie_library: Option<movie::Library>,
    /// Display's and InGameUI's script movies (MOVIE_PLAY_FULLSCREEN, _RADAR).
    screen_movie: Option<movie::Stream>,
    radar_movie: Option<movie::Stream>,
    /// The shell map's game behind the menus: no HUD, input or cursor; the frame draws
    /// `overlay` (the shell's windows) over the world.
    backdrop: bool,
    overlay: Option<render::Canvas>,
    volume_overrides: usize,
    volume_drag: Option<usize>,
    /// SelectionXlat's last group key (logic frame, group) for the double-tap look.
    last_group: Option<(u32, usize)>,
    /// LookAtXlat's camera bookmarks (Ctrl+F1-F8 save, F1-F8 recall).
    views: [Option<terrain::Location>; 8],
    /// The last MSG_SET_REPLAY_CAMERA sent: its frame and location.
    replay_camera: Option<(u32, terrain::Location)>,
    /// The last left click, for double-click detection.
    last_click: Option<(Instant, Option<u32>)>,
    /// The last alternate-scheme right click, for its double click.
    last_right: Option<Instant>,
    cursor_inside: bool,
    focused: bool,
    name: String,
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    last: Instant,
    next_redraw: Instant,
    cursor: [f32; 2],
    /// `Mouse::m_stillTime`: when the cursor last moved.
    still_since: Instant,
    /// Cursor at the last button press (left, right): a release nearby is a click.
    pressed: [[f32; 2]; 3],
    /// SelectionXlat's `m_lastClick` and `m_deselectDownCameraPosition`: when the
    /// right button went down and where the camera looked then.
    right_down: (Instant, [f32; 2]),
    /// SelectionXlat's `m_dragSelecting`: the left press has moved past
    /// DragTolerance and is a box selection until released.
    drag_selecting: bool,
    /// InGameUI's force attack, waypoint and prefer selection modes, which the
    /// CommandMap's modifier-only BEGIN_/END_ meta events set.
    force_attack: bool,
    waypoint_mode: bool,
    prefer_selection: bool,
    shift: bool,
    ctrl: bool,
    alt: bool,
    /// `InGameUI::m_cameraTrackingDrawable`: the camera follows the first selected
    /// object until nothing is selected.
    tracking: bool,
    /// `m_duringDoubleClickAttackMoveGuardHintTimer` (UI frames) and its stashed
    /// ground point: the double-click guard's fading GUARD_AREA decal.
    guard_hint: Option<(u32, [f32; 3])>,
    /// The game's setup scenario (a file's, a save's or a replay's).
    source: serde_json::Value,
    /// TheRecorder's mode for this game.
    recorder: Recorder,
    /// TheCampaignManager's state when the game is a campaign mission (saved with it).
    campaign: Option<campaign::State>,
    /// PopupSaveLoad.wnd over the quit menu.
    save_load: Option<saveload::Menu>,
    /// The interface's 30 Hz frames (the save description's caret).
    ui_frame: u32,
    /// A save or replay to play instead of this game (`doLoadGame`).
    next: Option<Start>,
    export: PathBuf,
    /// The tick the session scenario was last written at.
    saved: u32,
    log: log::Log,
    perf: perf::Perf,
    laps: perf::Laps,
    event_start: Option<Instant>,
    /// When the event loop went to sleep, for the frame's `idle` phase.
    wait_start: Option<Instant>,
    error: Option<String>,
}
impl App<'_> {
    /// Adds the last non-redraw event's handling time to the frame's `events` phase.
    fn event_time(&mut self) {
        if let Some(start) = self.event_start.take() {
            self.laps.add("events", start.elapsed());
        }
    }
    /// Rewrites the session scenario with this session's messages up to the tick
    /// reached, so it always replays the latest session, and a recorded game's Last
    /// Replay with them (RecorderClass flushes each frame's commands; this file is
    /// rewritten on the session's schedule and at the game's end).
    fn save_session(&mut self) {
        self.saved = self.player.world.tick();
        let session = input::session(&self.source, &self.player);
        let mut result = input::write_session(&session, &self.export);
        if let Recorder::Record(header) = &mut self.recorder {
            header.frames = self.player.world.tick();
            header.end_time = persist::unix_now();
            let path = persist::replay_path(
                std::path::Path::new(persist::REPLAY_DIR),
                persist::LAST_REPLAY,
            );
            result = result.and(persist::write_replay(&path, header, &session));
        }
        if let Err(error) = result {
            let line = format!("Session save failed: {error}");
            crate::report!("{line}");
            self.log.line(&self.player, &line);
        }
    }
    /// `GameState::saveGame` of the running world, then "Game save complete" (or the
    /// error box).
    fn save_game(&mut self, file: Option<String>, description: String) {
        let info = persist::SaveInfo {
            description,
            date: persist::SaveDate::now(),
            map_label: persist::map_leaf(&persist::scenario_map(&self.source)).to_owned(),
            campaign: self.campaign.clone(),
            mission_map: String::new(),
            view: Some(self.terrain.camera.view_state()),
        };
        let dir = std::path::Path::new(persist::SAVE_DIR);
        let world = self.player.world.core().save();
        let client = serde_json::json!({
            "ghosts": &self.terrain.ghosts,
            "trees": &self.player.forest.trees,
            "radar": &self.triggers.radar,
            "particles": self.player.particles.as_ref().map(|p| p.save()),
            "tints": &self.player.tints,
            "stealth": &self.player.stealth,
            "beacons": (&self.player.beacons.live, &self.player.beacons.hidden),
            "sway": &self.player.sway,
            "academy": &self.player.academy,
            "animations": self.player.model_states.iter()
                .map(|(unit, b)| (unit, b.animation_fractions()))
                .collect::<Vec<_>>(),
        });
        match persist::write_save_with(
            dir,
            file.as_deref(),
            &info,
            &self.source,
            &world,
            Some(&client),
        ) {
            Ok(_) => self.message("GUI:GameSaveComplete"),
            Err(error) => {
                crate::report!("Saving the game: {error}");
                let bar = &self.player.control_bar;
                let mut message =
                    scene::MessageBox::new(bar, false, "GUI:Error", "GUI:ErrorSavingGame", false);
                message.message = message.message.replace("%s", &error);
                self.confirm = Some((message, Action::Panel));
            }
        }
    }
    /// The save/load menu's answer.
    fn save_load_outcome(&mut self, outcome: saveload::Outcome) {
        match outcome {
            saveload::Outcome::Close => self.save_load = None,
            saveload::Outcome::Save { file, description } => {
                self.save_load = None;
                self.save_game(file, description);
            }
            saveload::Outcome::Load(path) => {
                // doLoadGame destroys the quit menu; the host replaces the game.
                self.save_load = None;
                self.next = Some(Start::Save(path));
            }
        }
    }
    fn window_focus(&mut self, focused: bool) {
        self.focused = focused;
        if !focused {
            self.dragging = [false; 3];
            self.look_at.release();
            self.volume_drag = None;
            self.terrain.camera.clear_keys();
            self.shift = false;
            self.ctrl = false;
            self.alt = false;
            self.force_attack = false;
            self.waypoint_mode = false;
            self.prefer_selection = false;
        }
        if let Some(window) = &self.window {
            let mode = if focused {
                CursorGrabMode::Confined
            } else {
                CursorGrabMode::None
            };
            if let Err(error) = window.set_cursor_grab(mode) {
                crate::report!("Game client cursor grab {mode:?}: {error}");
            }
        }
    }
    /// Takes over the host's window and renderer: the game's world and art upload,
    /// the arrow cursor and the window's focus.
    fn attach(&mut self, window: Arc<Window>, mut renderer: Renderer) {
        renderer.set_terrain(&self.terrain);
        self.terrain.camera.screen = renderer.size();
        self.cursors.set(&window, "Arrow");
        window.set_title(&format!("rgenerals / {}", self.name));
        let focused = window.has_focus();
        self.window = Some(window);
        self.renderer = Some(renderer);
        self.window_focus(focused);
        self.last = Instant::now();
    }
    /// doDisableInput: the end-of-game window took the local player's input.
    /// A replay's quit menu is QuitNoSave.wnd (ToggleQuitMenu).
    /// QuitNoSave.wnd: a replay, or a network game (isInMultiplayerGame).
    fn no_save(&self) -> bool {
        matches!(self.recorder, Recorder::Playback(_)) || self.player.network.is_some()
    }
    fn quit_prefix(&self) -> &'static str {
        if self.no_save() {
            scene::QUIT_NO_SAVE
        } else {
            scene::QUIT
        }
    }
    /// A logical canvas point in window pixels.
    fn window_pixels(&self, at: [f32; 2]) -> [f32; 2] {
        let [w, h] = self.terrain.camera.screen;
        [at[0] * w / render::WIDTH, at[1] * h / render::HEIGHT]
    }
    /// LookAtTranslator's `getInputEnabled`, with the game client's menus and focus.
    fn scroll_input(&self) -> bool {
        !self.input_disabled()
            && self.options.is_none()
            && !self.quit
            && self.focused
            && self.cursor_inside
    }
    fn input_disabled(&self) -> bool {
        (self.player.world.core().script_engine()).is_some_and(|e| e.ending.input_disabled)
    }
    fn fail(&mut self, event_loop: &ActiveEventLoop, error: impl ToString) {
        self.error = Some(error.to_string());
        event_loop.exit();
    }
    /// `ShowControlBar(FALSE)`: the default stage, its slide up from the bottom and
    /// the special power shortcut bar's slide-in again.
    fn show_control_bar(&mut self) {
        let p = &mut self.player;
        p.bar_hidden = false;
        p.bar_low = false;
        p.bar_slide.enter();
        p.shortcut_slide.shown = false;
    }
    /// `HideControlBar(TRUE)`: hidden at once, closing the purchase science screen.
    fn hide_control_bar(&mut self) {
        self.player.bar_hidden = true;
        self.generals = false;
    }
    fn action(&mut self, action: Action) {
        let player = &mut self.player;
        match action {
            Action::Pause => {
                player.toggle_pause();
                let state = if player.paused { "Paused" } else { "Resumed" };
                self.log.line(player, state);
            }
            Action::Step => {
                player.single_step();
                self.log.line(player, "Stepped one tick");
            }
            Action::Restart if player.network.is_some() => {
                // surrenderQuitMenu: a network game's Restart is Surrender.
                self.quit = false;
                let ally_won = player.world.core().local_victory_state()[0];
                if !ally_won
                    && let Err(error) = input::send(
                        player,
                        rgenerals_sim::objects::Message::SelfDestruct { transfer: true },
                    )
                {
                    crate::report!("Surrender: {error}");
                }
            }
            Action::Restart => {
                // QuitMenu's Restart leaves the menu and its pause behind. A replay
                // plays its file again (playbackFile); any other game is a new game,
                // which records a new Last Replay.
                if !matches!(self.recorder, Recorder::Playback(_)) {
                    self.recorder = Recorder::Record(replay_header(&self.source));
                }
                self.quit = false;
                self.quit_closing = false;
                self.speech = 0;
                self.script_sounds = 0;
                self.script_sounds_at = 0;
                self.script_sounds_named = 0;
                self.sound_suspends = 0;
                self.audio_removals = 0;
                self.script_camera = script_camera::State::default();
                (self.screen_movie, self.radar_movie) = (None, None);
                self.volume_overrides = 0;
                // The restarted game is a new session; the old one is kept.
                log::keep_previous(&self.export);
                self.log = log::Log::create(&self.export.with_file_name("game.log"));
                self.perf = perf::Perf::create(&self.export.with_file_name("perf.log"));
                player.restart();
                player.paused = false;
                self.terrain.camera.zoom_limited = true;
                self.show_control_bar();
                self.audio.reset();
                self.triggers.reset();
                self.save_session();
            }
            // Developer keys without stock windows report on the terminal and the log.
            Action::Slower | Action::Faster => {
                if action == Action::Slower {
                    player.slower();
                } else {
                    player.faster();
                }
                let line = format!("Playback speed {}", player.speed_label());
                crate::report!("{line}");
                self.log.line(player, &line);
            }
            Action::Slot(slot) => {
                let slots = input::command_slots(&self.player);
                if let Some(slot) = slots.iter().find(|s| s.slot == slot) {
                    // A disabled button answers GUIClickDisabled; an enabled command
                    // button GUICommandBarClick, then its UnitSpecificSound.
                    if slot.availability != rgenerals_sim::command::Availability::Ready {
                        self.ui("GUIClickDisabled");
                    } else {
                        self.ui("GUICommandBarClick");
                        self.press_slot(slot);
                        let core = self.player.world.core();
                        let local = self.player.local;
                        let name = &slot.button.name;
                        self.triggers.button(&mut self.audio, core, name, local);
                    }
                }
            }
            Action::Shortcut(index) => {
                if let Some(shortcut) = input::shortcut_slots(&self.player).get(index) {
                    // GadgetButtonSetAltSound: shortcut buttons click GUIGenShortcutClick.
                    if shortcut.slot.availability != rgenerals_sim::command::Availability::Ready {
                        self.ui("GUIClickDisabled");
                    } else {
                        self.ui("GUIGenShortcutClick");
                        let (message, mode) = input::press_shortcut(&self.player, shortcut);
                        if let Some(message) = message {
                            self.send(message);
                        }
                        if let Some(mode) = mode {
                            self.mode = mode;
                        }
                    }
                }
            }
            Action::Queue(row) => {
                if let Some(entry) = input::queue_rows(&self.player).get(row) {
                    self.ui("GUICommandBarClick");
                    self.send(entry.cancel.clone());
                }
            }
            Action::Look(at) => self.terrain.camera.set_look_at(at),
            Action::PlaceBeacon => {
                self.ui("GUIClick");
                self.mode = input::Mode::Beacon;
            }
            Action::DeleteBeacon => {
                self.ui("GUIClick");
                self.send(rgenerals_sim::objects::Message::RemoveBeacon);
            }
            Action::ClearBeaconText => {
                self.ui("GUIClick");
                if let Some((_, text)) = &mut self.player.beacons.entry {
                    text.clear();
                }
            }
            Action::ObserverPlayer(row) => {
                self.ui("GUIClick");
                if let Some(row) = observer::rows(&self.player).get(row) {
                    let id = row.player;
                    let core = self.player.world.core();
                    self.player.observer.look_at(core, id);
                }
            }
            Action::Mute(slot, muted) => {
                self.ui("GUIClick");
                self.player.muted[slot] = muted;
            }
            Action::ObserverCancel => {
                self.ui("GUIClick");
                self.player.observer.cancel();
            }
            Action::IdleWorker => {
                if let Some((message, at)) = input::next_idle_worker(&self.player) {
                    self.send(message);
                    self.terrain.camera.set_look_at(at);
                }
            }
            Action::ToggleBar => {
                self.ui("GUIClick");
                self.player.bar_low = !self.player.bar_low;
            }
            Action::Generals => {
                self.ui("GUIClick");
                self.generals = !self.generals;
                if self.generals {
                    self.player.general_star.opened();
                }
            }
            Action::Purchase(index) => {
                let slots = input::purchase_slots(&self.player);
                if let Some(message) = slots
                    .get(index)
                    .and_then(|(_, slot)| input::purchase_message(&self.player, slot))
                {
                    self.ui("GUICommandBarClick");
                    self.send(message);
                } else if index < slots.len() {
                    self.ui("GUIClickDisabled");
                }
            }
            Action::Quit => {
                // ToggleQuitMenu: an open options menu goes back first; otherwise the
                // menu toggles, pausing a skirmish game while it is up.
                self.ui("GUIClick");
                let ending = (self.player.world.core().script_engine())
                    .is_some_and(|e| e.ending.end_timer.is_some());
                if self.options.is_some() {
                    self.options = None;
                    self.volume_drag = None;
                } else if self.save_load.is_some() {
                    // The save/load window goes back first.
                    self.save_load = None;
                } else if self.quit {
                    self.quit = false;
                    self.player.paused = false;
                    let back = if self.no_save() {
                        "QuitNoSaveBack"
                    } else {
                        "QuitFullBack"
                    };
                    let (bar, w) = (&self.player.control_bar, &mut self.windows);
                    self.transitions.reverse(back, bar, w);
                    self.quit_closing = true;
                } else if !ending {
                    // The script engine's game ending refuses the menu. Only a game
                    // that is not a network game pauses under it.
                    self.quit = true;
                    self.player.paused = self.player.network.is_none();
                    self.diplomacy = false;
                    self.generals = false;
                    self.terrain.camera.clear_keys();
                    self.dragging = [false; 3];
                    let group = if self.no_save() {
                        "QuitNoSave"
                    } else {
                        "QuitFull"
                    };
                    let (bar, w) = (&self.player.control_bar, &mut self.windows);
                    self.transitions.remove(group, false, w);
                    self.transitions.set_group(group, false, bar, w);
                }
            }
            Action::Exit => {
                // exitQuitMenu: a network game's player self-destructs, then leaves
                // (handleLocalPlayerLeaving).
                if player.network.is_some() {
                    if let Err(error) = input::send(
                        player,
                        rgenerals_sim::objects::Message::SelfDestruct { transfer: true },
                    ) {
                        crate::report!("Exit: {error}");
                    }
                    player.leave_network();
                }
                self.exit = true;
            }
            Action::SaveLoad => {
                // QuitMenu's ButtonSaveLoad: SaveLoadMenuInit with SLLT_SAVE_AND_LOAD.
                self.ui("GUIClick");
                let map = persist::scenario_map(&self.source);
                let leaf = persist::map_leaf(&map);
                let name = leaf.strip_suffix(".map").unwrap_or(leaf).to_owned();
                self.save_load = Some(saveload::Menu::new(
                    "PopupSaveLoad.wnd:",
                    saveload::Layout::SaveAndLoad,
                    std::path::Path::new(persist::SAVE_DIR),
                    name,
                ));
            }
            Action::Diplomacy => {
                // ToggleDiplomacy hides the quit menu first.
                self.ui("GUIClick");
                if self.quit {
                    self.quit = false;
                    self.player.paused = false;
                }
                self.diplomacy = !self.diplomacy;
            }
            Action::Options => {
                self.ui("GUIClick");
                let presets = display::Presets::load(&self.player.control_bar);
                let size = self
                    .renderer
                    .as_ref()
                    .map_or([800, 600], |r| r.size().map(|v| v as u32));
                self.options = Some(
                    scene::Options::new(
                        self.audio.preferences(),
                        self.controls,
                        self.display,
                        &presets,
                        true,
                        size,
                    )
                    .with_lan_ips(
                        rgenerals_scenario::lan::local_ips(),
                        &shell::saved_lan_ip(std::path::Path::new("artifacts")),
                    ),
                );
                self.terrain.camera.clear_keys();
                self.dragging = [false; 3];
                self.shift = false;
                self.ctrl = false;
                self.alt = false;
                self.force_attack = false;
                self.waypoint_mode = false;
                self.prefer_selection = false;
            }
            Action::Combo(_) | Action::Pick(..) | Action::AdvancedAccept | Action::AdvancedBack => {
                self.ui("GUIClick");
                if let Some(values) = &mut self.options {
                    values.act(action);
                }
            }
            Action::CloseCombo => {
                if let Some(values) = &mut self.options {
                    values.act(action);
                }
            }
            Action::Volume(index, value) => {
                if let Some(values) = &mut self.options {
                    values.set_slider(index, value);
                }
                self.volume_drag = Some(index);
            }
            Action::Check(index) => {
                if let Some(values) = &mut self.options {
                    values.toggle(index);
                }
            }
            Action::AcceptOptions => {
                if let Some(values) = self.options.take() {
                    self.audio.set_preferences(values.volumes);
                    if let Err(error) = save_audio_preferences(values.volumes) {
                        crate::report!("Audio options: {error}");
                    }
                    self.apply_controls(values.controls);
                    if let Err(error) = save_controls(values.controls) {
                        crate::report!("Mouse options: {error}");
                    }
                    self.display = values.accepted_display();
                    let presets = display::Presets::load(&self.player.control_bar);
                    self.display_settings = self.display.settings(&presets);
                    if let Err(error) = save_display(&self.display) {
                        crate::report!("Display options: {error}");
                    }
                }
                self.volume_drag = None;
                self.ui("GUIClick");
            }
            Action::CancelOptions => {
                self.options = None;
                self.volume_drag = None;
                self.ui("GUIClick");
            }
            Action::DefaultOptions => {
                let presets = display::Presets::load(&self.player.control_bar);
                let scroll = self.terrain.camera.control.default_scroll;
                if let Some(values) = &mut self.options {
                    values.defaults(self.audio.bank.settings.defaults, scroll, &presets);
                }
                self.ui("GUIClick");
            }
            Action::Panel => {}
        }
        self.last = Instant::now();
    }
    /// LookAtTranslator's MSG_SET_REPLAY_CAMERA (SaveCameraInReplays, on unless
    /// Options.ini says otherwise; its check box is hidden): a recorded single player
    /// or skirmish game keeps the view location once a frame when it changed.
    fn record_replay_camera(&mut self) {
        let tick = self.player.world.tick();
        let location = self.terrain.camera.location();
        if !matches!(self.recorder, Recorder::Record(_))
            || self.player.network.is_some()
            || self.player.local.is_none()
            || self.player.finished()
            || self
                .replay_camera
                .is_some_and(|(t, l)| t == tick || l == location)
        {
            return;
        }
        self.replay_camera = Some((tick, location));
        let (target, yaw, pitch, zoom) = location;
        let message = rgenerals_sim::objects::Message::SetReplayCamera {
            target,
            yaw,
            pitch,
            zoom,
        };
        if let Err(error) = input::send(&mut self.player, message) {
            crate::report!("replay camera: {error}");
        }
    }
    /// GameLogicDispatch's MSG_SET_REPLAY_CAMERA in a replay with UseCameraInReplays:
    /// the looked-at player's recorded view, once no camera movement runs.
    fn follow_replay_camera(&mut self, from: u32) {
        if let Some(location) = observer::replay_camera(&self.player, from)
            && self.script_camera.movement_finished()
        {
            self.terrain.camera.set_location(location);
        }
    }
    /// Queue a GameMessage on the shared world's current frame.
    fn send(&mut self, message: rgenerals_sim::objects::Message) {
        // RecorderClass::cullBadCommands: a replay drops the game client's own commands.
        if matches!(self.recorder, Recorder::Playback(_)) {
            return;
        }
        let line = match input::send(&mut self.player, message) {
            Ok(record) => {
                self.voice(&record.message);
                presentation::message_text(&record)
            }
            Err(error) => format!("input rejected: {error}"),
        };
        crate::report!("{line}");
        self.log.line(&self.player, &line);
    }
    /// A loaded save: the scripts' earlier speech, sounds, volume overrides,
    /// background-sound suspends, removals and camera requests stay handled; the
    /// original saves no audio state and only the view's angle and position.
    fn skip_script_history(&mut self) {
        let core = self.player.world.core();
        self.script_camera.skip_to(core);
        let Some(engine) = core.script_engine() else {
            return;
        };
        self.speech = engine.speech.len();
        self.script_sounds = engine.sounds.len();
        self.script_sounds_at = engine.sounds_at.len();
        self.script_sounds_named = engine.sounds_named.len();
        self.audio_removals = engine.audio_removals.len();
        self.volume_overrides = engine.volume_overrides.len();
        self.sound_suspends = engine.sound_suspends.len();
    }
    /// The audio frame (presentation only): the logic frames' sounds, the scripts'
    /// music, then the manager's update with the tactical view's microphone.
    fn hear(&mut self) {
        self.network_frame();
        // GameLogic::setGamePaused pauses the playing audio, the music too unless a
        // script's popup message paused the game (popupMessage's pauseMusic FALSE).
        let popup = (self.player.in_game.popup.as_ref()).is_some_and(|p| p.pause);
        let paused = self.player.paused.then_some(!popup);
        if paused != self.audio_paused {
            if let Some(music) = self.audio_paused {
                self.audio.pause(false, music);
            }
            if let Some(music) = paused {
                self.audio.pause(true, music);
            }
            self.audio_paused = paused;
        }
        let pending = std::mem::take(&mut self.player.sounds);
        let core = self.player.world.core();
        let local = self.player.local;
        self.audio.set_local(local);
        self.triggers.frame(&mut self.audio, core, pending, local);
        for label in std::mem::take(&mut self.triggers.messages) {
            self.message(&label);
        }
        for name in std::mem::take(&mut self.player.in_game.sounds) {
            self.ui(name);
        }
        let core = self.player.world.core();
        // SPEECH_PLAY's dialog events.
        if let Some(engine) = core.script_engine() {
            self.audio.set_script_volumes(engine.presentation.volumes);
            for (_, name) in engine.speech.iter().skip(self.speech) {
                let mut event = audio::Event::new(name);
                event.player = self.player.local;
                self.audio.add(&mut event, core);
            }
            self.speech = engine.speech.len();
            for (name, volume) in engine.volume_overrides.iter().skip(self.volume_overrides) {
                self.audio.set_volume_override(name, *volume);
            }
            self.volume_overrides = engine.volume_overrides.len();
            // PLAY_SOUND_EFFECT: a logical sound for the local player.
            for (_, name) in engine.sounds.iter().skip(self.script_sounds) {
                let mut event = audio::Event::new(name);
                event.player = self.player.local;
                self.audio.add(&mut event, core);
            }
            self.script_sounds = engine.sounds.len();
            // PLAY_SOUND_EFFECT_AT: the same at the waypoint.
            for (_, name, at) in engine.sounds_at.iter().skip(self.script_sounds_at) {
                let mut event = audio::Event::at(name, *at);
                event.player = self.player.local;
                self.audio.add(&mut event, core);
            }
            self.script_sounds_at = engine.sounds_at.len();
            // SOUND_PLAY_NAMED: a logical sound on the object.
            for (_, name, id) in engine.sounds_named.iter().skip(self.script_sounds_named) {
                let mut event = audio::Event::object(name, *id);
                self.audio.add(&mut event, core);
            }
            self.script_sounds_named = engine.sounds_named.len();
            for &(_, suspend) in engine.sound_suspends.iter().skip(self.sound_suspends) {
                self.audio.suspend_sounds(suspend);
            }
            self.sound_suspends = engine.sound_suspends.len();
            for event in engine.audio_removals.iter().skip(self.audio_removals) {
                self.audio.remove_matching(event.as_deref());
            }
            self.audio_removals = engine.audio_removals.len();
        }
        self.audio.music(core);
        let listener = self.listener();
        // shouldPlayLocally: an inactive local player hears as the player its
        // observer bar looks at.
        let observed = observer::bar_on(&self.player).then_some(self.player.observer.look);
        self.audio.set_observed(observed);
        self.audio.update(core, &listener);
    }
    fn listener(&self) -> audio::Listener {
        // The camera works in view space ([x, height, y]); the sound world is game space.
        let view = |v: [f32; 3]| [v[0], v[2], v[1]];
        audio::Listener {
            ground: view(self.terrain.camera.target()),
            camera: view(self.terrain.camera.eye()),
            local: self.player.local,
            view: Some(self.terrain.camera.vectors()),
        }
    }
    /// OptionsMenu's saveOptions: the mouse mode applies at once; retaliation reaches
    /// the logic through Player::update's next whole second.
    fn apply_controls(&mut self, controls: scene::Controls) {
        self.controls = controls;
        self.player.retaliation = Some(controls.retaliation);
    }
    /// `clearPopupMessageData` (ButtonOk, or MSG_CLEAR_INGAME_POPUP_MESSAGE): a
    /// pausing popup resumes the game.
    fn close_popup(&mut self) {
        self.ui("GUIClick");
        if let Some(popup) = self.player.in_game.popup.take()
            && popup.pause
        {
            self.player.paused = false;
        }
    }
    /// The network's notices and disconnect screen each frame: the screen hides the
    /// chat, quit menu and diplomacy as it comes up (`DisconnectMenu::showScreen`).
    fn network_frame(&mut self) {
        // populateBeacon as the control bar's context follows the selection.
        let selected = scene::selected_beacon(&self.player);
        let p = &mut self.player;
        p.beacons.follow(p.world.core(), selected, p.local);
        let Some(network) = &mut self.player.network else {
            return;
        };
        let local = network.peer.local();
        let notices = network.peer.take_notices();
        if self.net.follow(&self.player.control_bar, &network.peer) {
            self.quit = false;
            self.quit_closing = false;
            self.player.paused = false;
            self.diplomacy = false;
        }
        self.net.notices(&mut self.player, notices, local);
    }
    /// A network game's keys: the disconnect screen's chat entry takes every key while
    /// it is up; the chat line takes them while shown; otherwise Enter opens it to
    /// everyone and Backspace to allies (MSG_META_CHAT_EVERYONE/ALLIES), unless the
    /// quit menu is up. True when the key was the network's.
    fn network_key(&mut self, event: &winit::event::KeyEvent) -> bool {
        let down = event.state == ElementState::Pressed;
        let code = event.physical_key;
        let escape = code == PhysicalKey::Code(KeyCode::Escape);
        let enter = matches!(
            code,
            PhysicalKey::Code(KeyCode::Enter | KeyCode::NumpadEnter)
        );
        let backspace = code == PhysicalKey::Code(KeyCode::Backspace);
        let text = event.text.as_deref();
        let Some(network) = &mut self.player.network else {
            return false;
        };
        if self.net.disconnect {
            if down && let Some(line) = self.net.disconnect_key(enter, backspace, text) {
                network.peer.send_disconnect_chat(line);
            }
            return true;
        }
        if self.net.chat_open {
            if down {
                let local = network.peer.local();
                if let Some(line) = self.net.chat_key(escape, enter, backspace, text)
                    && let Some(line) = netui::NetUi::outgoing(&mut self.player, &line)
                {
                    let mask = self.net.mask(&self.player, local);
                    if let Some(network) = &mut self.player.network {
                        network.peer.send_chat(line, mask);
                    }
                }
            }
            return true;
        }
        if self.player.beacons.entry.is_some() {
            return self.beacon_key(event);
        }
        if down && !event.repeat && !self.quit && (enter || backspace) {
            let kind = if enter {
                netui::ChatType::Everyone
            } else {
                netui::ChatType::Allies
            };
            self.net.open(kind);
            return true;
        }
        false
    }
    /// EditBeaconText with the keyboard focus (GadgetTextEntryInput, BeaconWindowInput):
    /// typed text, Backspace and the arrow and Tab keys stay in the entry; Enter
    /// sends MSG_SET_BEACON_TEXT for a lone selection (GEM_EDIT_DONE); Escape
    /// deselects everything. Ctrl and Alt combinations, Delete and the function and
    /// paging keys go on to the game. True when the key was the entry's.
    fn beacon_key(&mut self, event: &winit::event::KeyEvent) -> bool {
        use beacon::EntryKey;
        let PhysicalKey::Code(code) = event.physical_key else {
            return false;
        };
        let key = match code {
            _ if self.ctrl || self.alt => EntryKey::Passed,
            KeyCode::Escape => EntryKey::Escape,
            KeyCode::Enter | KeyCode::NumpadEnter => EntryKey::Enter,
            KeyCode::Backspace => EntryKey::Backspace,
            KeyCode::ArrowUp
            | KeyCode::ArrowDown
            | KeyCode::ArrowLeft
            | KeyCode::ArrowRight
            | KeyCode::Tab => EntryKey::Navigation,
            KeyCode::Delete
            | KeyCode::PageUp
            | KeyCode::PageDown
            | KeyCode::Home
            | KeyCode::End
            | KeyCode::CapsLock
            | KeyCode::F1
            | KeyCode::F2
            | KeyCode::F3
            | KeyCode::F4
            | KeyCode::F5
            | KeyCode::F6
            | KeyCode::F7
            | KeyCode::F8
            | KeyCode::F9
            | KeyCode::F10
            | KeyCode::F11
            | KeyCode::F12 => EntryKey::Passed,
            _ => match event.text.as_deref() {
                Some(text) => EntryKey::Text(text),
                None => EntryKey::Navigation,
            },
        };
        if event.state != ElementState::Pressed {
            return key != EntryKey::Passed;
        }
        let lone = input::selection(&self.player).len() == 1;
        let max = beacon_text_length(&self.player);
        match self.player.beacons.entry_key(key, lone, max) {
            None => false,
            Some(beacon::EntryAction::Deselect) => {
                self.send(rgenerals_sim::objects::Message::DestroySelectedGroup);
                true
            }
            Some(beacon::EntryAction::Send(text)) => {
                // ControlBarCallback filters the text before MSG_SET_BEACON_TEXT.
                let text = self.player.control_bar.language_filter.filter_line(&text);
                self.send(rgenerals_sim::objects::Message::SetBeaconText { text });
                true
            }
            Some(beacon::EntryAction::Nothing) => true,
        }
    }
    /// A click on the network windows.
    fn network_click(&mut self, click: netui::Click) {
        let Some(network) = &mut self.player.network else {
            return;
        };
        match click {
            netui::Click::Clear => {
                self.net.entry.clear();
            }
            netui::Click::Vote(slot) => {
                if let Some(row) = netui::NetUi::row(&network.peer, slot) {
                    self.net.press_vote(row);
                }
                network.peer.vote(slot);
                self.ui("GUIClick");
            }
            netui::Click::Quit => {
                self.net.press_quit();
                self.player.quit_network();
                self.ui("GUIClick");
                self.exit = true;
            }
            netui::Click::Panel => {}
        }
    }
    /// `InGameUI::message` of a label on the current frame.
    fn message(&mut self, label: &str) {
        let p = &mut self.player;
        let frame = p.world.tick();
        p.in_game.message(&p.control_bar, label, frame);
    }
    /// An interface sound of the local player.
    /// The scripts' client requests InGameUi collected: script movies open over
    /// the display (Display::playMovie) or in the radar window (InGameUI::playMovie)
    /// and play to their last frame; OBJECT_FORCE_SELECT deselects everything,
    /// selects the object, plays its sound and centers the view at once if asked.
    fn script_requests(&mut self, seconds: f32) {
        for (name, radar) in std::mem::take(&mut self.player.in_game.movies) {
            let vfs = self.audio.vfs();
            let library = self
                .movie_library
                .get_or_insert_with(|| movie::Library::load(vfs));
            let mut stream = library.open(vfs, &name);
            if let Some(pcm) = stream.as_mut().and_then(movie::Stream::take_audio) {
                self.audio.play_movie(pcm);
            }
            if radar {
                self.radar_movie = stream;
            } else {
                self.screen_movie = stream;
            }
        }
        for movie in [&mut self.screen_movie, &mut self.radar_movie] {
            if let Some(stream) = movie {
                stream.advance(seconds);
                if stream.finished() {
                    *movie = None;
                }
            }
        }
        for (object, center, sound) in std::mem::take(&mut self.player.in_game.force_selects) {
            let Some(position) = self.player.world.core().object(object).map(|o| o.position) else {
                continue;
            };
            self.send(rgenerals_sim::objects::Message::DestroySelectedGroup);
            self.send(rgenerals_sim::objects::Message::CreateSelectedGroup {
                new_group: true,
                objects: vec![object],
            });
            self.ui(&sound);
            if center {
                self.script_camera
                    .move_to_now(&mut self.terrain.camera, position);
            }
        }
    }
    fn ui(&mut self, name: &str) {
        let core = self.player.world.core();
        let local = self.player.local;
        self.triggers.ui(&mut self.audio, core, name, local);
    }
    /// `pickAndPlayUnitVoiceResponse` for an accepted command.
    fn voice(&mut self, message: &rgenerals_sim::objects::Message) {
        use rgenerals_sim::objects::Message;
        // A new group takes effect next tick; other commands go to the selection.
        let objects = match message {
            Message::CreateSelectedGroup { objects, .. } => objects.clone(),
            _ => input::selection(&self.player),
        };
        let waypoint = matches!(message, Message::AddWaypoint { .. });
        let core = self.player.world.core();
        self.triggers
            .respond(&mut self.audio, core, &objects, message, waypoint);
    }
    fn press_slot(&mut self, slot: &input::Slot) {
        let (message, mode) = input::press_slot(&mut self.player, slot);
        if let Some(message) = message {
            self.send(message);
        }
        if let Some(mode) = mode {
            self.mode = mode;
        }
    }
    fn select(&mut self, objects: Vec<u32>) {
        self.send(rgenerals_sim::objects::Message::DestroySelectedGroup);
        if !objects.is_empty() {
            self.send(rgenerals_sim::objects::Message::CreateSelectedGroup {
                new_group: true,
                objects,
            });
        }
    }
    /// The structure being placed, at its anchor or the cursor, for the preview.
    fn placement(&self) -> Option<(String, u32, [f32; 3], f32)> {
        let input::Mode::Place {
            unit,
            builder,
            angle,
            anchor,
            ..
        } = &self.mode
        else {
            return None;
        };
        let at = anchor.or_else(|| input::ground(&self.terrain, &self.player, self.cursor))?;
        Some((unit.clone(), *builder, at, *angle))
    }
    /// A left press on the world.
    fn left_press(&mut self) {
        if let input::Mode::Place { anchor, .. } = &mut self.mode {
            *anchor = input::ground(&self.terrain, &self.player, self.cursor);
        }
    }
    /// A left release: place, run the armed command, box select or click select.
    /// Whether the cursor is within Mouse.ini's DragTolerance window pixels of
    /// `pressed` on both axes.
    fn within_drag_tolerance(&self, pressed: [f32; 2]) -> bool {
        let tolerance = self.player.control_bar.drag_tolerance[0];
        let [x, y] = self.window_pixels(self.cursor);
        let [px, py] = self.window_pixels(pressed);
        (x - px).abs().round() <= tolerance && (y - py).abs().round() <= tolerance
    }
    fn left_release(&mut self, drag: bool) {
        if let input::Mode::Place {
            unit,
            builder,
            angle,
            anchor: Some(position),
            power,
        } = self.mode.clone()
        {
            // PlaceEventTranslator: canMakeUnit again (a hacker may have stolen the
            // cash), then the location. Its four refusals keep the placement armed.
            // A special power construction always may (BuildAssistant::canMakeUnit).
            use rgenerals_sim::command::CanMake;
            let core = self.player.world.core();
            let can_make = if power.is_some() {
                CanMake::Ok
            } else {
                core.can_make_unit(builder, &unit)
            };
            let label = match can_make {
                CanMake::Ok => None,
                CanMake::NoMoney => {
                    self.triggers.eva.set("InsufficientFunds");
                    Some("GUI:NotEnoughMoneyToBuild")
                }
                CanMake::QueueFull => Some("GUI:ProductionQueueFull"),
                CanMake::ParkingPlacesFull => Some("GUI:ParkingPlacesFull"),
                CanMake::MaxedOutForPlayer => Some("GUI:UnitMaxedOut"),
                CanMake::NoPrereq => {
                    self.mode = input::Mode::Normal;
                    return;
                }
            };
            if let Some(label) = label {
                self.message(label);
                return;
            }
            if let Some(label) = core.placement_refusal(builder, &unit, position, angle) {
                // displayCantBuildMessage says why, the builder says it cannot build
                // there, and the anchor is let go.
                self.triggers.no_build(&mut self.audio, core, builder);
                self.message(label);
                if let input::Mode::Place { anchor, .. } = &mut self.mode {
                    *anchor = None;
                }
                return;
            }
            self.mode = input::Mode::Normal;
            // The Sneak Attack: MSG_DO_SPECIAL_POWER_AT_LOCATION from the builder.
            if let Some(power) = power {
                self.send(rgenerals_sim::objects::Message::DoSpecialPowerAtLocation {
                    power,
                    position,
                    angle,
                    source: Some(builder),
                });
                return;
            }
            self.send(rgenerals_sim::objects::Message::DozerConstruct {
                unit,
                position,
                angle,
            });
            return;
        }
        if self.mode != input::Mode::Normal {
            // GUICommandTranslator fires the armed command in either mouse scheme.
            let pick = input::pick(&self.terrain, &self.player, self.cursor);
            self.fire_mode(pick);
            return;
        }
        if drag {
            let start = self.pressed[0];
            let group = input::box_select(&self.terrain, &self.player, start, self.cursor);
            // SelectionXlat: a drag that selects more than one records a drag selection.
            if group.len() > 1 {
                self.player.academy.drag_selections += 1;
            }
            if !group.is_empty() {
                self.select(group);
            }
            return;
        }
        let pick = input::pick(&self.terrain, &self.player, self.cursor);
        let now = Instant::now();
        // The force attack mode commands with the default scheme's left button.
        if self.force_attack
            && !self.controls.alternate_mouse
            && let Some(message) = input::force_fire_message(&self.player, pick)
        {
            self.send(message);
            self.last_click = None;
            return;
        }
        let double = self
            .last_click
            .filter(|(at, _)| now.duration_since(*at) < Duration::from_millis(DOUBLE_CLICK_MS));
        // SelectionXlat MSG_MOUSE_LEFT_DOUBLE_CLICK (not in force attack mode, on a
        // local mass-selectable unit): select it alone, then its equivalents on
        // screen (across the map with Alt); Shift keeps the old selection too.
        if let (Some(input::Pick::Actor(id)), Some((_, Some(last)))) = (pick, double)
            && id == last
            && !self.force_attack
            && input::mass_selectable_local(&self.player, id)
        {
            let old = if self.prefer_selection {
                input::selection(&self.player)
            } else {
                vec![]
            };
            let found = input::matching(&self.terrain, &self.player, &[id], Some(!self.alt));
            if let Some(label) = found.label(&self.player) {
                self.message(label);
            }
            self.select(vec![id]);
            if let Some(message) = found.message() {
                self.send(message);
            }
            if !old.is_empty() {
                self.send(rgenerals_sim::objects::Message::CreateSelectedGroup {
                    new_group: false,
                    objects: old,
                });
            }
            self.last_click = None;
            return;
        }
        self.last_click = Some((
            now,
            pick.and_then(|p| match p {
                input::Pick::Actor(id) => Some(id),
                input::Pick::Ground(_) => None,
            }),
        ));
        let alternate = self.controls.alternate_mouse;
        if let Some(input::Pick::Ground(position)) = pick
            && !alternate
            && self.controls.double_click_guard
            && double.is_some_and(|(_, last)| last.is_none())
        {
            // CommandXlat MSG_MOUSE_LEFT_DOUBLE_CLICK: guard the spot (GUARDMODE_NORMAL).
            self.send(rgenerals_sim::objects::Message::DoGuardPosition { position, mode: 0 });
            self.player.academy.double_click_orders += 1;
            self.guard_hint = Some((GUARD_HINT_FRAMES, position));
            self.last_click = None;
            return;
        }
        // The default scheme's left click commands on the ground and, by
        // contextCommandForNewSelection, on an object the selection can act on.
        let commands = !alternate
            && match pick {
                Some(input::Pick::Ground(_)) => true,
                Some(input::Pick::Actor(id)) => {
                    input::click_commands(&self.player, id, self.prefer_selection)
                }
                None => false,
            };
        if commands {
            self.command(pick);
            return;
        }
        if !alternate && !matches!(pick, Some(input::Pick::Actor(_))) {
            return;
        }
        if let Some(message) = input::select_message(&self.player, pick, self.prefer_selection) {
            self.send(message);
        }
    }
    /// The armed command's left click; a refused target keeps it armed.
    fn fire_mode(&mut self, pick: Option<input::Pick>) {
        let Some(message) = input::mode_message(&self.player, &self.mode, pick) else {
            return;
        };
        self.send(message);
        // issueSpecialPowerCommand: a shortcut-fired power that takes driving
        // input (Particle Cannon, Spectre) selects its source.
        if let input::Mode::Power {
            source,
            shortcut: true,
            ..
        } = self.mode
            && self.player.world.core().has_overridable_destination(source)
        {
            self.select(vec![source]);
        }
        self.mode = input::Mode::Normal;
    }
    /// CommandXlat's click command: evaluateContextCommand (DO_COMMAND); Alt is the
    /// waypoint mode, which turns a move into MSG_ADD_WAYPOINT
    /// (issueMoveToLocationCommand).
    fn command(&mut self, pick: Option<input::Pick>) {
        let at = input::ground(&self.terrain, &self.player, self.cursor);
        let message = input::click_message(&self.player, pick, at).map(|m| match m {
            rgenerals_sim::objects::Message::DoMoveTo { position } if self.waypoint_mode => {
                rgenerals_sim::objects::Message::AddWaypoint { position }
            }
            m => m,
        });
        if let Some(message) = message {
            self.send(message);
        }
    }
    /// A right click (SelectionXlat MSG_RAW_MOUSE_RIGHT_BUTTON_UP): cancel the armed
    /// command; else the default scheme deselects, and the alternate scheme commands
    /// (deselecting first while placing a structure).
    fn right_click(&mut self) {
        let placing = matches!(self.mode, input::Mode::Place { .. });
        if self.mode != input::Mode::Normal {
            self.mode = input::Mode::Normal;
            if !(placing && !input::selection(&self.player).is_empty()) {
                return;
            }
            self.send(rgenerals_sim::objects::Message::DestroySelectedGroup);
            return;
        }
        if !self.controls.alternate_mouse {
            if !input::selection(&self.player).is_empty() {
                self.send(rgenerals_sim::objects::Message::DestroySelectedGroup);
            }
            return;
        }
        let pick = input::pick(&self.terrain, &self.player, self.cursor);
        let now = Instant::now();
        let double = self
            .last_right
            .is_some_and(|at| now.duration_since(at) < Duration::from_millis(DOUBLE_CLICK_MS));
        self.last_right = (!double).then_some(now);
        if let Some(input::Pick::Ground(position)) = pick
            && double
            && self.controls.double_click_guard
        {
            // CommandXlat MSG_MOUSE_RIGHT_DOUBLE_CLICK in the alternate scheme.
            self.send(rgenerals_sim::objects::Message::DoGuardPosition { position, mode: 0 });
            self.player.academy.double_click_orders += 1;
            self.guard_hint = Some((GUARD_HINT_FRAMES, position));
            return;
        }
        if self.force_attack {
            if let Some(message) = input::force_fire_message(&self.player, pick) {
                self.send(message);
            }
            return;
        }
        self.command(pick);
    }
    /// LeftHUDInput: a radar press looks there with nothing selected, on the default
    /// scheme's right press or the alternate scheme's left press; otherwise it fires an
    /// armed position power there, attack-moves with Attack Move armed, or moves.
    fn radar_press(&mut self, at: [f32; 2], right: bool) {
        if input::selection(&self.player).is_empty() || right != self.controls.alternate_mouse {
            self.terrain.camera.set_look_at(at);
            return;
        }
        let core = self.player.world.core();
        let z = core
            .terrain()
            .and_then(|t| t.sample(at[0], at[1]).ok())
            .map_or(0.0, |s| s.height);
        let position = [at[0], at[1], z];
        match self.mode {
            input::Mode::Power {
                at_object: false, ..
            } => self.fire_mode(Some(input::Pick::Ground(position))),
            input::Mode::AttackMove => {
                self.send(rgenerals_sim::objects::Message::DoAttackMoveTo { position });
            }
            _ => self.send(rgenerals_sim::objects::Message::DoMoveTo { position }),
        }
    }
    /// A CommandMap meta event (CommandXlat, SelectionXlat, LookAtXlat and the
    /// GameClient handlers). Meta types the game does not use here do nothing.
    fn meta_event(&mut self, name: &str) {
        use rgenerals_sim::objects::Message;
        let network = self.player.network.is_some();
        if let Some(digit) = meta::numbered(name, "CREATE_TEAM") {
            return self.group_key(digit, GroupKey::Create);
        }
        if let Some(digit) = meta::numbered(name, "SELECT_TEAM") {
            return self.group_key(digit, GroupKey::Select);
        }
        if let Some(digit) = meta::numbered(name, "ADD_TEAM") {
            return self.group_key(digit, GroupKey::Add);
        }
        if let Some(digit) = meta::numbered(name, "VIEW_TEAM") {
            return self.group_key(digit, GroupKey::View);
        }
        if let Some(slot) = meta::numbered(name, "SAVE_VIEW").filter(|n| (1..=8).contains(n)) {
            // LookAtXlat's MSG_META_SAVE_VIEW: "Bookmark #%d set".
            self.views[slot - 1] = Some(self.terrain.camera.location());
            let p = &mut self.player;
            let line = ingame::format(
                ingame::text(&p.control_bar, "GUI:BookmarkXSet"),
                &[ingame::Arg::Num(slot as f64)],
            );
            let frame = p.world.tick();
            p.in_game.add_message_text(&p.control_bar, line, frame);
            return;
        }
        if let Some(slot) = meta::numbered(name, "VIEW_VIEW").filter(|n| (1..=8).contains(n)) {
            if let Some(at) = self.views[slot - 1] {
                self.terrain.camera.set_location(at);
            }
            return;
        }
        // InGameUI's keyboard camera keys.
        let camera = [
            "CAMERA_ROTATE_LEFT",
            "CAMERA_ROTATE_RIGHT",
            "CAMERA_ZOOM_IN",
            "CAMERA_ZOOM_OUT",
        ];
        for (index, key) in camera.iter().enumerate() {
            if name.strip_prefix("BEGIN_") == Some(key) {
                return self.terrain.camera.key(index, true);
            }
            if name.strip_prefix("END_") == Some(key) {
                return self.terrain.camera.key(index, false);
            }
        }
        let selected = !input::selection(&self.player).is_empty();
        let action = match name {
            "BEGIN_FORCEATTACK" | "END_FORCEATTACK" => {
                self.force_attack = name.starts_with("BEGIN");
                None
            }
            "BEGIN_WAYPOINTS" | "END_WAYPOINTS" => {
                self.waypoint_mode = name.starts_with("BEGIN");
                None
            }
            "BEGIN_PREFER_SELECTION" | "END_PREFER_SELECTION" => {
                self.prefer_selection = name.starts_with("BEGIN");
                None
            }
            "SELECT_MATCHING_UNITS" => {
                let found = input::select_matching(&self.terrain, &self.player);
                if let Some(label) = found.label(&self.player) {
                    self.message(label);
                }
                if let Some(message) = found.message() {
                    self.send(message);
                }
                None
            }
            "SELECT_ALL" | "SELECT_ALL_AIRCRAFT" => {
                let aircraft = name == "SELECT_ALL_AIRCRAFT";
                for message in input::select_all(&self.terrain, &self.player, aircraft) {
                    self.send(message);
                }
                None
            }
            "STOP" if selected => {
                self.send(Message::DoStop);
                None
            }
            "SCATTER" if selected => {
                self.send(Message::DoScatter);
                None
            }
            "CREATE_FORMATION" if selected => {
                self.send(Message::CreateFormation);
                None
            }
            "VIEW_LAST_RADAR_EVENT" => {
                // MSG_META_VIEW_LAST_RADAR_EVENT needs no radar.
                if let Some(at) = self.triggers.radar.last_event() {
                    self.terrain.camera.set_look_at([at[0], at[1]]);
                }
                None
            }
            "DIPLOMACY" => Some(Action::Diplomacy),
            // MSG_META_PLACE_BEACON arms Command_PlaceBeacon below MaxBeaconsPerPlayer.
            "PLACE_BEACON" => {
                if scene::beacon_button(&self.player) && scene::beacon_enabled(&self.player) {
                    self.mode = input::Mode::Beacon;
                }
                None
            }
            "DELETE_BEACON" if network => {
                self.send(Message::RemoveBeacon);
                None
            }
            // MSG_META_ALL_CHEER in a network game: AllCheerSound and MSG_DO_CHEER.
            "ALL_CHEER" if network => {
                let core = self.player.world.core();
                self.triggers
                    .misc_ui(&mut self.audio, core, "AllCheerSound");
                self.send(Message::DoCheer);
                None
            }
            "TAKE_SCREENSHOT" => {
                if let Some(renderer) = &mut self.renderer {
                    renderer.capture = true;
                }
                None
            }
            "SELECT_HERO" => {
                self.select_and_look(input::select_hero(&self.player));
                None
            }
            "VIEW_COMMAND_CENTER" => {
                if let Some(at) = input::command_center_view(&self.player) {
                    self.terrain.camera.set_look_at(at);
                }
                None
            }
            "SELECT_NEXT_UNIT" | "SELECT_PREV_UNIT" | "SELECT_NEXT_WORKER"
            | "SELECT_PREV_WORKER" => {
                let forward = name.starts_with("SELECT_NEXT");
                let workers = name.ends_with("WORKER");
                self.select_and_look(input::cycle_selection(&self.player, forward, workers));
                None
            }
            "CAMERA_RESET" => {
                self.terrain.reset_camera_angle();
                None
            }
            "TOGGLE_CONTROL_BAR" => {
                // ToggleControlBar(TRUE): no slide; showing switches to the default
                // stage.
                let p = &mut self.player;
                if p.bar_hidden {
                    p.bar_low = false;
                }
                p.bar_hidden = !p.bar_hidden;
                None
            }
            // TOGGLE_CAMERA_TRACKING_DRAWABLE sets tracking on; it never toggles it off.
            "TOGGLE_CAMERA_TRACKING_DRAWABLE" => {
                self.tracking = true;
                None
            }
            // A replay's m_TiVOFastMode, said with GUI:FF_ON or GUI:FF_OFF.
            "TOGGLE_FAST_FORWARD_REPLAY" if matches!(self.recorder, Recorder::Playback(_)) => {
                let p = &mut self.player;
                p.fast_forward = !p.fast_forward;
                let label = if p.fast_forward {
                    "GUI:FF_ON"
                } else {
                    "GUI:FF_OFF"
                };
                let line = ingame::text(&p.control_bar, label).to_owned();
                let frame = p.world.tick();
                p.in_game.add_message_text(&p.control_bar, line, frame);
                None
            }
            _ => None,
        };
        if let Some(action) = action {
            self.action(action);
        }
    }
    /// A letter key presses the visible, matching command button.
    fn hotkey(&mut self, key: char) -> bool {
        let slots = input::command_slots(&self.player);
        let Some(slot) = slots.iter().find(|s| s.hotkey == Some(key)) else {
            return false;
        };
        self.press_slot(slot);
        true
    }
    /// CREATE_TEAM (Ctrl+digit), SELECT_TEAM (digit), ADD_TEAM (Shift+digit) and
    /// VIEW_TEAM (Alt+digit; group 0 is ignored, as in SelectionXlat). Pressing the
    /// same select or add key again within 20 logic frames looks at the group's last
    /// member instead.
    fn group_key(&mut self, digit: usize, kind: GroupKey) {
        use rgenerals_sim::objects::Message;
        let core = self.player.world.core();
        let local = self.player.local;
        let alive = local.map_or_else(Vec::new, |p| core.squad_live_objects(p, digit));
        let last = alive
            .last()
            .and_then(|&id| core.object(id))
            .map(|o| [o.position[0], o.position[1]]);
        if kind == GroupKey::Create {
            // SelectionXlat's MSG_META_CREATE_TEAM: the selected, locally controlled
            // objects become the squad (processCreateTeamGameMessage).
            let objects = input::selection(&self.player)
                .into_iter()
                .filter(|&id| core.object(id).map(|o| Some(o.actor.player)) == Some(local))
                .collect();
            self.send(Message::CreateTeam {
                hotkey: digit,
                objects,
            });
            return;
        }
        if kind == GroupKey::View {
            if digit >= 1
                && let Some(at) = last
            {
                self.terrain.camera.set_look_at(at);
            }
            return;
        }
        let now = self.player.world.tick();
        let double = self
            .last_group
            .is_some_and(|(at, group)| group == digit && now.wrapping_sub(at) < 20);
        self.last_group = Some((now, digit));
        if double {
            if let Some(at) = last {
                self.terrain.camera.set_look_at(at);
            }
            return;
        }
        if kind == GroupKey::Add {
            // A selected structure is dropped first (the group force-attack exploit fix).
            let selected = input::selection(&self.player);
            let structure = selected
                .first()
                .and_then(|&id| core.object(id))
                .is_some_and(|o| self.player.templates[o.template].is_kind_of("STRUCTURE"));
            if structure {
                self.send(Message::DestroySelectedGroup);
            }
            self.send(Message::AddTeam { hotkey: digit });
        } else {
            // Player::processSelectTeamGameMessage: recordControlGroupsUsed.
            if !alive.is_empty() {
                self.player.academy.control_groups_used += 1;
            }
            self.send(Message::SelectTeam { hotkey: digit });
        }
    }
    /// A keyboard selection that also looks at its unit.
    fn select_and_look(&mut self, picked: Option<(rgenerals_sim::objects::Message, [f32; 2])>) {
        if let Some((message, at)) = picked {
            self.send(message);
            self.terrain.camera.set_look_at(at);
        }
    }
}
impl ApplicationHandler for App<'_> {
    /// The host creates the window and renderer (`Host::resumed`) and hands them over
    /// through `attach`.
    fn resumed(&mut self, _event_loop: &ActiveEventLoop) {}
    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        if self.exit {
            return;
        }
        self.event_time();
        if !matches!(event, WindowEvent::RedrawRequested) {
            self.event_start = Some(Instant::now());
        }
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let Some(renderer) = &mut self.renderer {
                    renderer.resize(size.width, size.height);
                    self.terrain.camera.screen = renderer.size();
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                if let Some(renderer) = &self.renderer {
                    let next = renderer.logical_position(position.x, position.y);
                    if self.options.is_some() {
                        self.cursor = next;
                        if let Some(i) = self.volume_drag
                            && let Some(value) = scene::volume_at(&self.player.control_bar, i, next)
                            && let Some(values) = &mut self.options
                        {
                            values.set_slider(i, value);
                        }
                        return;
                    }
                    if self.solo.dragging()
                        && let Some((g, _)) = scene::solo_list(&self.player)
                    {
                        self.solo.drag(&g, next);
                    }
                    if let Some(menu) = &mut self.save_load {
                        menu.drag(&self.player.control_bar, next);
                    }
                    let input = self.scroll_input();
                    let pixels = self.window_pixels(next);
                    self.look_at.mouse(pixels, &mut self.terrain.camera, input);
                    if next != self.cursor {
                        self.still_since = Instant::now();
                    }
                    self.cursor = next;
                    // Dragging an anchored placement rotates the structure.
                    if self.dragging[0]
                        && let input::Mode::Place {
                            anchor: Some(at), ..
                        } = &self.mode
                        && let Some(g) = input::ground(&self.terrain, &self.player, next)
                        && (g[0] - at[0]).hypot(g[1] - at[1]) > 4.0
                    {
                        let turned = (g[1] - at[1]).atan2(g[0] - at[0]);
                        if let input::Mode::Place { angle, .. } = &mut self.mode {
                            *angle = turned;
                        }
                    }
                }
            }
            WindowEvent::CursorEntered { .. } => self.cursor_inside = true,
            WindowEvent::CursorLeft { .. } => self.cursor_inside = false,
            WindowEvent::Focused(focused) => self.window_focus(focused),
            WindowEvent::MouseWheel { delta, .. } => {
                if self.options.is_some() {
                    return;
                }
                let amount = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 80.0,
                };
                if let Some(menu) = &mut self.save_load {
                    menu.wheel(&self.player.control_bar, amount > 0.0);
                    return;
                }
                if self.diplomacy
                    && let Some((g, _)) = scene::solo_list(&self.player)
                    && scene::inside(self.cursor, g.rect)
                {
                    self.solo.wheel(&g, amount > 0.0);
                    return;
                }
                // A notch is one spin (WHEEL_DELTA).
                let spin = if amount.abs() < 1.0 {
                    amount.signum() as i32
                } else {
                    amount.round() as i32
                };
                self.look_at.wheel(spin, &mut self.terrain.camera);
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let down = state == ElementState::Pressed;
                if button == MouseButton::Left && !down {
                    self.solo.release();
                    if let Some(menu) = &mut self.save_load {
                        menu.release();
                    }
                }
                if self.options.is_some() {
                    if button == MouseButton::Left {
                        if down {
                            let action = match &self.options {
                                Some(values) => scene::options_hit_test(
                                    &self.player.control_bar,
                                    values,
                                    self.cursor,
                                ),
                                None => Action::Panel,
                            };
                            self.action(action);
                        } else {
                            self.volume_drag = None;
                        }
                    }
                    return;
                }
                if let Some((message, then)) = &self.confirm {
                    if button == MouseButton::Left && down {
                        let then = *then;
                        match message.hit(&self.player.control_bar, self.cursor) {
                            Some(scene::Answer::Yes | scene::Answer::Ok) => {
                                self.ui("GUIClick");
                                self.confirm = None;
                                self.action(then);
                            }
                            Some(scene::Answer::No) => {
                                self.ui("GUIClick");
                                self.confirm = None;
                            }
                            None => {}
                        }
                    }
                    return;
                }
                if let Some(menu) = &mut self.save_load {
                    // The popup is modal over the quit menu.
                    if button == MouseButton::Left && down {
                        let skin = scene::Skin {
                            bar: &self.player.control_bar,
                            art: Some(&self.terrain.art),
                            cursor: self.cursor,
                            held: None,
                        };
                        let (clicked, outcome) = menu.press(&skin, self.ui_frame);
                        if clicked {
                            self.ui("GUIClick");
                        }
                        if let Some(outcome) = outcome {
                            self.save_load_outcome(outcome);
                        }
                    }
                    return;
                }
                if let Some(popup) = &self.player.in_game.popup {
                    // InGamePopupMessage: Ok closes it; a pausing one is modal, and
                    // the window keeps clicks on it.
                    let (ok, on) = scene::popup_hit(&self.player.control_bar, popup, self.cursor);
                    let modal = popup.pause;
                    if button == MouseButton::Left && down && ok {
                        self.close_popup();
                    }
                    if modal || on {
                        return;
                    }
                }
                if let Some(network) = &self.player.network
                    && let Some(click) =
                        self.net
                            .hit(&self.player.control_bar, &network.peer, self.cursor)
                {
                    if button == MouseButton::Left && down {
                        self.network_click(click);
                    }
                    return;
                }
                if self.quit {
                    if button == MouseButton::Left && down {
                        // QuitMenu's Exit and Restart ask first (QuitMessageBoxYesNo,
                        // MessageBoxYesNo); a skirmish is not a multiplayer game.
                        let (prefix, enabled) = (self.quit_prefix(), !self.input_disabled());
                        let action =
                            scene::quit_hit_test(&self.player, self.cursor, prefix, enabled);
                        let bar = &self.player.control_bar;
                        let ask = match action {
                            Action::Exit => Some(scene::MessageBox::new(
                                bar,
                                true,
                                "GUI:QuitPopupTitle",
                                "GUI:QuitPopupMessage",
                                true,
                            )),
                            Action::Restart if self.player.network.is_some() => {
                                Some(scene::MessageBox::new(
                                    bar,
                                    false,
                                    "GUI:SurrenderConfirmationTitle",
                                    "GUI:SurrenderConfirmation",
                                    true,
                                ))
                            }
                            Action::Restart => Some(scene::MessageBox::new(
                                bar,
                                false,
                                "GUI:RestartConfirmationTitle",
                                "GUI:RestartConfirmation",
                                true,
                            )),
                            _ => None,
                        };
                        if let Some(message) = ask {
                            self.ui("GUIClick");
                            self.confirm = Some((message, action));
                        } else {
                            self.action(action);
                        }
                    }
                    return;
                }
                if self.input_disabled() {
                    return;
                }
                if self.diplomacy
                    && button == MouseButton::Left
                    && down
                    && let Some((g, _)) = scene::solo_list(&self.player)
                    && self.solo.press(&g, self.cursor).is_some()
                {
                    return;
                }
                if self.diplomacy
                    && button == MouseButton::Left
                    && down
                    && let Some(action) = scene::diplomacy_hit_test(&self.player, self.cursor)
                {
                    self.action(action);
                    return;
                }
                let index = match button {
                    MouseButton::Left => 0,
                    MouseButton::Right => 1,
                    MouseButton::Middle => 2,
                    _ => return,
                };
                // Mouse::isClick: a release within DragTolerance window pixels a side
                // and DragToleranceMS of its press is a click.
                let click = self.within_drag_tolerance(self.pressed[index]);
                if down {
                    if index == 0
                        && matches!(self.recorder, Recorder::Playback(_))
                        && scene::replay_button_hit(&self.player, self.cursor)
                    {
                        self.ui("GUIClick");
                        return;
                    }
                    if index < 2
                        && let Some(action) = scene::hit_test(
                            &self.player,
                            self.terrain.radar.as_ref(),
                            self.generals,
                            self.cursor,
                        )
                    {
                        // The windows eat the right button, except the radar's.
                        match action {
                            Action::Look(at) => self.radar_press(at, index == 1),
                            action if index == 0 => self.action(action),
                            _ => {}
                        }
                        return;
                    }
                    self.pressed[index] = self.cursor;
                    self.dragging[index] = true;
                    if index == 0 {
                        self.drag_selecting = false;
                    } else if index == 1 {
                        self.right_down = (Instant::now(), self.terrain.camera.look_at());
                    }
                    let pixels = self.window_pixels(self.cursor);
                    match index {
                        0 => self.left_press(),
                        1 => {
                            let input = self.scroll_input();
                            self.look_at.right_down(pixels, self.dragging[0], input);
                        }
                        _ => self.look_at.middle_down(pixels),
                    }
                    return;
                }
                if self.dragging[index] {
                    self.dragging[index] = false;
                    match index {
                        0 => {
                            let drag = std::mem::take(&mut self.drag_selecting) || !click;
                            self.left_release(drag);
                        }
                        1 => {
                            self.look_at.right_up();
                            // SelectionXlat's right button up: also within
                            // DragToleranceMS of the press, with the camera moved no
                            // more than DragTolerance3D.
                            let [_, feet, ms] = self.player.control_bar.drag_tolerance;
                            let (at, look) = self.right_down;
                            let now = self.terrain.camera.look_at();
                            if click
                                && at.elapsed().as_secs_f32() * 1000.0 <= ms
                                && (now[0] - look[0]).hypot(now[1] - look[1]) <= feet
                            {
                                self.right_click();
                            }
                        }
                        _ => {
                            if self.look_at.middle_up() {
                                self.terrain.reset_camera_angle();
                            }
                        }
                    }
                }
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                let old = meta::modifiers(self.ctrl, self.alt, self.shift);
                self.shift = modifiers.state().shift_key();
                self.ctrl = modifiers.state().control_key();
                self.alt = modifiers.state().alt_key();
                let new = meta::modifiers(self.ctrl, self.alt, self.shift);
                // MetaEventTranslator's mods-only change.
                let map = &self.player.control_bar.meta_map;
                if let Some(name) = meta::modifiers_changed(map, old, new) {
                    let name = name.to_owned();
                    self.meta_event(&name);
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let down = event.state == ElementState::Pressed;
                if self.options.is_some() {
                    if down && event.physical_key == PhysicalKey::Code(KeyCode::Escape) {
                        self.action(Action::CancelOptions);
                    } else if down && event.physical_key == PhysicalKey::Code(KeyCode::Enter) {
                        self.action(Action::AcceptOptions);
                    }
                    return;
                }
                if self.confirm.is_some() {
                    if down && event.physical_key == PhysicalKey::Code(KeyCode::Escape) {
                        self.confirm = None;
                    }
                    return;
                }
                // InGamePopupMessageInput: the focused popup closes on Enter or
                // Escape's release.
                if let Some(popup) = &self.player.in_game.popup {
                    let code = event.physical_key;
                    if code == PhysicalKey::Code(KeyCode::Enter)
                        || code == PhysicalKey::Code(KeyCode::Escape)
                    {
                        if !down {
                            self.close_popup();
                        }
                        return;
                    }
                    if popup.pause {
                        return;
                    }
                }
                if let Some(menu) = &mut self.save_load {
                    if down {
                        let code = event.physical_key;
                        let escape = code == PhysicalKey::Code(KeyCode::Escape);
                        let backspace = code == PhysicalKey::Code(KeyCode::Backspace);
                        if let Some(outcome) = menu.key(escape, backspace, event.text.as_deref()) {
                            self.save_load_outcome(outcome);
                        }
                    }
                    return;
                }
                if self.player.network.is_some() && self.network_key(&event) {
                    return;
                }
                // MSG_META_OPTIONS (Escape) toggles the quit menu, which keeps the
                // other keys while it is up; Escape first closes the diplomacy window
                // (DiplomacyInput's KEY_ESC). CommandTranslator passes it even while a
                // script disables input, so a cinematic can be paused.
                if event.physical_key == PhysicalKey::Code(KeyCode::Escape) {
                    if down && !event.repeat {
                        if self.diplomacy && !self.quit {
                            self.diplomacy = false;
                        } else {
                            self.action(Action::Quit);
                        }
                    }
                    return;
                }
                if self.input_disabled() {
                    return;
                }
                if self.quit {
                    return;
                }
                let PhysicalKey::Code(code) = event.physical_key else {
                    return;
                };
                // MetaEventTranslator: a CommandMap match is eaten (its autorepeat sends
                // nothing); TOGGLE_FAST_FORWARD_REPLAY keeps the key for the others.
                let mods = meta::modifiers(self.ctrl, self.alt, self.shift);
                if let Some(name) = meta::key(&self.player.control_bar.meta_map, code, mods, !down)
                {
                    let name = name.to_owned();
                    if !event.repeat {
                        self.meta_event(&name);
                    }
                    if name != "TOGGLE_FAST_FORWARD_REPLAY" {
                        return;
                    }
                }
                // LookAtTranslator scrolls with the raw arrow keys.
                let input = self.scroll_input();
                let selecting = self.dragging[0];
                if self.look_at.key(code, down, selecting, input) {
                    return;
                }
                // HotKeyTranslator: a release without modifiers presses the visible
                // command button whose label marks that key.
                if !down
                    && mods == 0
                    && let Some(key) = letter(code)
                    && self.hotkey(key)
                {
                    return;
                }
                if !down || event.repeat {
                    return;
                }
                // The game client's own keys, outside the CommandMap (Ctrl+Shift).
                let (ctrl, shift) = (self.ctrl, self.shift);
                let action = match code {
                    KeyCode::KeyF if ctrl && shift => {
                        self.terrain.reveal = !self.terrain.reveal;
                        self.terrain.invalidate_fog();
                        None
                    }
                    KeyCode::KeyG if ctrl && shift => {
                        self.terrain.show_grid = !self.terrain.show_grid;
                        if let Some(renderer) = &mut self.renderer {
                            renderer.set_terrain(&self.terrain);
                        }
                        None
                    }
                    KeyCode::KeyM if ctrl && shift => {
                        // Under the cursor: the picked object, else the ground.
                        let core = self.player.world.core();
                        let at = match input::pick(&self.terrain, &self.player, self.cursor) {
                            Some(input::Pick::Actor(id)) => core.object(id).map(|o| o.position),
                            Some(input::Pick::Ground(p)) => Some(p),
                            None => None,
                        };
                        let line = match at {
                            Some(p) => {
                                let n = self.log.mark(&self.player, [p[0], p[1]]);
                                format!("Mark {n} at T{}", self.player.world.tick())
                            }
                            None => "Mark: no ground under the cursor".to_string(),
                        };
                        crate::report!("{line}");
                        None
                    }
                    KeyCode::KeyR if ctrl && shift => Some(Action::Restart),
                    KeyCode::Pause => Some(Action::Pause),
                    KeyCode::Period => Some(Action::Step),
                    KeyCode::Equal | KeyCode::NumpadAdd => Some(Action::Faster),
                    KeyCode::Minus | KeyCode::NumpadSubtract => Some(Action::Slower),
                    _ => None,
                };
                if let Some(action) = action {
                    self.action(action);
                }
            }
            WindowEvent::RedrawRequested => {
                let now = Instant::now();
                let elapsed = now.duration_since(self.last);
                let multiplier = self.script_camera.time_multiplier.0;
                let before = self.player.world.tick();
                self.record_replay_camera();
                self.player.sway.view = Some(self.terrain.camera.clone());
                self.player.advance(elapsed, multiplier);
                self.follow_replay_camera(before);
                self.transition_credit = (self.transition_credit + elapsed.as_secs_f32()).min(0.25);
                while self.transition_credit >= 1.0 / 30.0 {
                    self.transition_credit -= 1.0 / 30.0;
                    self.transitions.update(&mut self.windows);
                    // ControlBar::update's AnimateWindowManager, and a drawn frame of
                    // the view filter's fade.
                    self.player.bar_slide.advance();
                    self.script_camera.cinematic.filter_frame();
                    // W3DDisplay::draw counts the cinematic text's frames down.
                    if let Some(text) = &mut self.player.in_game.cinematic {
                        text.frames -= 1;
                        if text.frames == 0 {
                            self.player.in_game.cinematic = None;
                        }
                    }
                    let eye = self.terrain.camera.eye();
                    self.terrain.camera.shaker_angles =
                        self.script_camera.shakers.step([eye[0], eye[2], eye[1]]);
                    self.ui_frame += 1;
                    self.triggers.radar.update_glow();
                    // WaterTracksRenderSystem::update steps every drawn frame.
                    self.player.waves.advance();
                    // ScriptActions::doDisableInput (DISABLE_INPUT, victory, defeat):
                    // deselectAllDrawables, clearAttackMoveToMode, setWaypointMode(FALSE)
                    // and LookAtTranslator::resetModes.
                    let disabled = self.input_disabled();
                    if disabled && !self.input_was_disabled {
                        if self
                            .player
                            .local
                            .is_some_and(|p| !self.player.world.core().selection(p).is_empty())
                        {
                            self.send(rgenerals_sim::objects::Message::DestroySelectedGroup);
                        }
                        if self.mode == input::Mode::AttackMove {
                            self.mode = input::Mode::Normal;
                        }
                        self.terrain.waypoint_mode = false;
                        self.waypoint_mode = false;
                        self.look_at.reset_modes();
                    }
                    self.input_was_disabled = disabled;
                    // ControlBar::update's getStarImage, after the rank and point
                    // notices; a rise plays the ControlBarArrow pointing at the button.
                    let core = self.player.world.core();
                    if let Some(rank) = self.player.local.and_then(|p| core.rank_of(p)) {
                        let (level, points) = (rank.level, rank.purchase_points);
                        if self.player.general_star.update(level, points) && !self.input_disabled()
                        {
                            self.windows.arrow = scene::arrow_image(&self.player);
                            let (bar, w) = (&self.player.control_bar, &mut self.windows);
                            self.transitions.set_group("ControlBarArrow", false, bar, w);
                        }
                    }
                    let core = self.player.world.core();
                    self.player.observer.update(core);
                    // ControlBar::update's cameo flashes over the shown command buttons.
                    let shown: Vec<String> = input::command_slots(&self.player)
                        .into_iter()
                        .map(|s| s.button.name)
                        .collect();
                    if let Some(engine) = self.player.world.core().script_engine() {
                        let requests = engine.cameo_flashes.clone();
                        (self.player.cameo_flash).update(&requests, &shown, self.ui_frame);
                    }
                    // ControlBar::update: the shortcut bar slides while any shortcut
                    // power is owned (hasAnyShortcutSpecialPower).
                    let valid = !input::shortcut_slots(&self.player).is_empty();
                    let shown = !self.player.bar_hidden;
                    self.player.shortcut_slide.update(valid, shown);
                    // createCommandHint counts the guard hint down each client frame.
                    if let Some((frames, _)) = &mut self.guard_hint {
                        *frames -= 1;
                        if *frames == 0 {
                            self.guard_hint = None;
                        }
                    }
                }
                if self.quit_closing && self.transitions.finished() {
                    self.quit_closing = false;
                }
                for name in std::mem::take(&mut self.windows.sounds) {
                    self.ui(&name);
                }
                self.laps.start();
                self.hear();
                self.log.observe(&self.player);
                self.laps.lap("hear/log");
                let t = &mut self.terrain;
                if let Some(particles) = &mut self.player.particles {
                    // doScreenShake: View::shake at the view's own position.
                    let view = t.camera.target();
                    let at = [view[0], view[2], view[1]];
                    let shakes = self.script_camera.screen_shakes.drain(..);
                    particles.shakes.extend(shakes.map(|kind| (at, kind)));
                    particles.camera_shake(&mut t.camera);
                }
                // The client frames since the last draw: one a rendered frame at
                // most the FPS limit a second.
                let seconds = elapsed.as_secs_f32().min(0.1);
                let frames = seconds * self.player.fps.clamp(1, 60) as f32;
                let factor = self.controls.scroll_factor;
                let frames = self.look_at.frame(frames, &mut t.camera, factor);
                t.camera.advance(seconds, frames);
                // GameClient selection tracking precedes Display's camera updates.
                let tracking = if self.tracking {
                    let first = input::selection(&self.player).first().copied();
                    let at = first
                        .and_then(|id| self.player.world.core().object(id))
                        .map(|o| [o.position[0], o.position[1]]);
                    self.tracking = at.is_some();
                    at
                } else {
                    None
                };
                // The tactical view keeps 80% of the display above a shown, raised
                // control bar (ShowControlBar, setDefaultControlBarConfig).
                let p = &self.player;
                t.camera.view_height = if self.backdrop || p.bar_hidden || p.bar_low {
                    1.0
                } else {
                    0.8
                };
                self.script_requests(seconds);
                let t = &mut self.terrain;
                self.script_camera.clock_ms = cinematic::now_ms();
                // doModCameraMoveToSelection's mean of the selected drawables.
                let core = self.player.world.core();
                let positions: Vec<[f32; 3]> = input::selection(&self.player)
                    .iter()
                    .filter_map(|&id| core.object(id).map(|o| o.position))
                    .collect();
                self.script_camera.selection_center = (!positions.is_empty()).then(|| {
                    let n = positions.len() as f32;
                    let sum = |k: usize| positions.iter().map(|p| p[k]).sum::<f32>() / n;
                    [sum(0), sum(1)]
                });
                let scripted = script_camera::frame(
                    &mut self.script_camera,
                    self.player.world.core(),
                    &mut t.camera,
                    tracking,
                );
                // Slave mode: a gone object ends it; its first draw module's bone
                // transform replaces the camera's (none without such a bone).
                let core = self.player.world.core();
                if (self.script_camera.slave.as_ref())
                    .is_some_and(|(id, _)| core.object(*id).is_none())
                {
                    self.script_camera.slave = None;
                }
                let slave = self.script_camera.slave.as_ref().and_then(|(id, bone)| {
                    (self.player.particles.as_ref()).and_then(|p| p.bone_world(core, *id, bone))
                });
                self.terrain.camera.set_slave(slave);
                // doLetterBoxMode's HideControlBar(TRUE) and ShowControlBar(FALSE).
                for show in std::mem::take(&mut self.script_camera.cinematic.bar) {
                    if show {
                        self.show_control_bar();
                    } else {
                        self.hide_control_bar();
                    }
                }
                let t = &mut self.terrain;
                if !self.player.paused {
                    t.camera.settle(frames, scripted);
                }
                if let Err(error) = t.update_actor_poses(&self.player) {
                    self.fail(event_loop, error);
                    return;
                }
                self.laps.lap_parts("poses", &mut t.laps);
                // InGameUI::setScrolling's SCROLL cursor, turned to the scroll.
                let scrolling = if self.look_at.scroll.is_some() {
                    Some(cursor::scroll(self.look_at.amount))
                } else {
                    None
                };
                let cursor_name = if let Some(scroll) = scrolling {
                    scroll
                } else if self.options.is_some()
                    || self.quit
                    || (self.diplomacy
                        && scene::diplomacy_hit_test(&self.player, self.cursor).is_some())
                    || scene::hit_test(
                        &self.player,
                        self.terrain.radar.as_ref(),
                        self.generals,
                        self.cursor,
                    )
                    .is_some()
                {
                    "Arrow"
                } else if self.guard_hint.is_some() {
                    "ForceAttackGround"
                } else {
                    cursor::name(
                        &self.player,
                        &self.mode,
                        input::pick(&self.terrain, &self.player, self.cursor),
                        self.force_attack,
                        self.waypoint_mode,
                    )
                };
                if let Some(window) = &self.window
                    && !self.backdrop
                {
                    self.cursors.set(window, cursor_name);
                }
                // Mouse::setVisibility: doDisableInput hides the cursor until
                // doEnableInput (the game client's own menus and the shell keep it).
                let hidden = !self.backdrop
                    && ((self.input_disabled() && self.options.is_none() && !self.quit)
                        || self.cursors.resourceless());
                if let Some(window) = &self.window
                    && hidden != self.cursor_hidden
                {
                    self.cursor_hidden = hidden;
                    window.set_cursor_visible(!hidden);
                }
                self.laps.lap("cursor");
                self.last = now;
                // SelectionXlat's MSG_RAW_MOUSE_POSITION: moving the held left
                // button past DragTolerance starts a drag selection.
                if self.dragging[0] && !self.within_drag_tolerance(self.pressed[0]) {
                    self.drag_selecting = true;
                }
                let drag = (self.drag_selecting && self.mode == input::Mode::Normal)
                    .then_some(self.pressed[0]);
                text::begin_frame();
                // The detail options' GlobalData settings.
                self.terrain.display = self.display_settings;
                let display_fps = self.player.display_fps();
                if let Some(particles) = &mut self.player.particles {
                    particles.max_particles =
                        Some(self.display_settings.max_particles.max(0) as usize);
                    // W3DDisplay::draw: the level for the average frame rate, or
                    // VeryHigh with dynamic LOD off.
                    let level = if self.display_settings.dynamic_lod {
                        particles.lib.find_dynamic_lod(display_fps)
                    } else {
                        particles::VERY_HIGH
                    };
                    particles.set_dynamic_lod(level);
                }
                let d = self.display_settings;
                (self.player.tracks).set_detail(
                    d.track_edges,
                    d.track_opaque_edges,
                    d.track_fade_ms,
                );
                let p = &mut self.player;
                let (core, bar, local) = (p.world.core(), &p.control_bar, p.local);
                p.in_game
                    .superweapons(core, bar, |owner| presentation::house_of(bar, local, owner));
                p.in_game.named_timers(core, bar);
                // m_superweaponHiddenByScript hides the timers, which keep counting.
                let presentation = core.script_engine().map(|e| &e.presentation);
                if presentation.and_then(|p| p.superweapon_display) == Some(false) {
                    p.in_game.shown.clear();
                }
                // The shell map's script fade draws over its world, under the windows.
                let backdrop = self.backdrop.then(|| {
                    let mut canvas = self.overlay.take().unwrap_or_default();
                    canvas.fade = (self.player.world.core().script_engine())
                        .and_then(|e| e.fade.as_ref())
                        .map(|f| (f.kind, f.value));
                    canvas
                });
                // ListboxSolo's AUTOSCROLL as briefing entries arrive.
                if self.diplomacy
                    && let Some((g, rows)) = scene::solo_list(&self.player)
                    && rows.len() != self.solo_rows
                {
                    self.solo_rows = rows.len();
                    self.solo.autoscroll(&g);
                }
                let canvas = backdrop.unwrap_or_else(|| {
                    scene::draw(&scene::Hud {
                        held: self.dragging[0].then_some(self.pressed[0]),
                        player: &self.player,
                        view: Some(&self.terrain),
                        cursor: self.cursor,
                        still_ms: self.still_since.elapsed().as_millis().min(u32::MAX as u128)
                            as u32,
                        drag,
                        generals: self.generals,
                        options: self.options.as_ref(),
                        radar_events: &self.triggers.radar.events,
                        attack_glow: self.triggers.radar.glowing(),
                        radar_movie: self.radar_movie.as_ref().map(|m| &m.frame),
                        quit: self.quit || self.quit_closing,
                        quit_prefix: self.quit_prefix(),
                        save_enabled: !self.input_disabled(),
                        diplomacy: self.diplomacy,
                        solo: self.solo,
                        transitions: Some((&self.transitions, &self.windows)),
                    })
                });
                let mut canvas = canvas;
                if let Some(menu) = &self.save_load {
                    let skin = scene::Skin {
                        bar: &self.player.control_bar,
                        art: Some(&self.terrain.art),
                        cursor: self.cursor,
                        held: self.dragging[0].then_some(self.pressed[0]),
                    };
                    menu.draw(&mut canvas, &skin, self.ui_frame, &|_| None);
                }
                if let Some(popup) = &self.player.in_game.popup {
                    let skin = scene::Skin {
                        bar: &self.player.control_bar,
                        art: Some(&self.terrain.art),
                        cursor: self.cursor,
                        held: self.dragging[0].then_some(self.pressed[0]),
                    };
                    scene::popup(&mut canvas, &skin, popup);
                }
                if let Some(network) = &self.player.network {
                    let skin = scene::Skin {
                        bar: &self.player.control_bar,
                        art: Some(&self.terrain.art),
                        cursor: self.cursor,
                        held: self.dragging[0].then_some(self.pressed[0]),
                    };
                    let (player, frame) = (&self.player, self.ui_frame);
                    self.net
                        .draw(&mut canvas, &skin, player, &network.peer, frame);
                }
                if let Some((message, _)) = &self.confirm {
                    // gogoMessageBox's modal dimming under the box.
                    let screen = [0.0, 0.0, render::WIDTH, render::HEIGHT];
                    canvas.fill(screen, [0.0, 0.0, 0.0, 0.5]);
                    let skin = scene::Skin {
                        bar: &self.player.control_bar,
                        art: Some(&self.terrain.art),
                        cursor: self.cursor,
                        held: self.dragging[0].then_some(self.pressed[0]),
                    };
                    message.draw(&mut canvas, &skin);
                }
                // drawVideoBuffer: Display's script movie over the whole screen.
                if let Some(movie) = &self.screen_movie {
                    canvas.videos.push(render::VideoDraw {
                        rect: [0.0, 0.0, render::WIDTH, render::HEIGHT],
                        after: canvas.vertices.len(),
                        frame: movie.frame.clone(),
                    });
                }
                // renderLetterBox draws black over the interface and the mouse.
                let screen = self.terrain.camera.screen;
                let clock = cinematic::now_ms();
                if let Some(bars) = self.script_camera.cinematic.bars(clock, screen) {
                    let (w, h) = (render::WIDTH, render::HEIGHT);
                    let rows = bars.height * h / screen[1];
                    canvas.offset = [0.0; 2];
                    canvas.fill([0.0, 0.0, w, rows], [0.0, 0.0, 0.0, bars.alpha]);
                    if bars.bottom {
                        canvas.fill([0.0, h - rows, w, h], [0.0, 0.0, 0.0, bars.alpha]);
                    }
                }
                // The cinematic text over the black: white, wrapped centered 20 pixels
                // inside the display, at 90% of its height and centered (20 pixels in
                // when wider).
                if let Some(cinematic) = &self.player.in_game.cinematic {
                    let [px, py] = text::pixel();
                    let font = &cinematic.font;
                    let lines = text::wrap(font, &cinematic.text, render::WIDTH - 20.0 * px);
                    let widest = lines
                        .iter()
                        .map(|l| text::width(font, l))
                        .fold(0.0, f32::max);
                    let x = if widest > render::WIDTH {
                        20.0 * px
                    } else {
                        ((render::WIDTH / px - widest / px) / 2.0).trunc() * px
                    };
                    let mut y = (render::HEIGHT / py * 0.9).trunc() * py;
                    canvas.offset = [0.0; 2];
                    for line in &lines {
                        let indent = (widest - text::width(font, line)) / 2.0;
                        canvas.text(x + indent, y, font, line, [1.0; 4]);
                        y += text::height(font);
                    }
                }
                canvas.view_filter = script_camera::view_filter(
                    &mut self.script_camera,
                    self.player.world.tick(),
                    &mut self.terrain.camera,
                );
                self.laps.lap("hud");
                let placement = self.placement();
                self.terrain.bibs.clear();
                let ghost = placement.as_ref().map(|(unit, builder, at, angle)| {
                    let core = self.player.world.core();
                    let (legal, blocker) = core.placement_preview(*builder, unit, *at, *angle);
                    // InGameUI: an illegal spot draws the ghost's red bib and one on
                    // the object in the way.
                    if !legal {
                        let ghost = core.bib_corners(Err((unit, *at, *angle)), 0.0);
                        let them = blocker.and_then(|(id, extra)| core.bib_corners(Ok(id), extra));
                        self.terrain.bibs.extend(ghost.into_iter().chain(them));
                    }
                    terrain::Ghost {
                        unit,
                        position: *at,
                        angle: *angle,
                        legal,
                    }
                });
                self.laps.lap("ghost");
                self.terrain.waypoint_mode = self.waypoint_mode;
                if let Some(renderer) = &mut self.renderer {
                    if self.terrain.art_dirty {
                        renderer.set_art(&self.terrain.art);
                        self.terrain.art_dirty = false;
                    }
                    let (instances, extra) =
                        self.terrain.frame_instances(&self.player, ghost.as_ref());
                    self.laps.lap("instances");
                    let [eye, right, up] = self.terrain.camera.basis();
                    let visible = self.terrain.particle_box();
                    let (mut vertices, mut batches) = match &mut self.player.particles {
                        Some(p) => {
                            let (v, b, field) =
                                particles::geometry(p, eye, right, up, terrain::FOOT, visible);
                            p.field_count = field;
                            (v, b)
                        }
                        None => Default::default(),
                    };
                    self.laps.lap("geometry");
                    // The armed command's radius cursor follows the mouse
                    // (InGameUI::setRadiusCursor / handleRadiusCursor, RadiusDecal::update).
                    // The guard hint's GUARD_AREA stays at its point, fading by a tenth
                    // of its timer instead of throbbing.
                    let hint = self.guard_hint.and_then(|(frames, at)| {
                        let first = *input::selection(&self.player).first()?;
                        let core = self.player.world.core();
                        let decal = self.player.control_bar.radius_cursors.get("GUARD_AREA")?;
                        let owner = core.object(first)?.actor.player;
                        let radius = core.std_guard_range(first)?;
                        Some((
                            (decal, radius, owner),
                            at,
                            Some((frames as f32 * 0.1).min(1.0)),
                        ))
                    });
                    // Over a working radar, the cursor stands for the radar's world
                    // point (Radar::screenPixelToWorld).
                    let shown = hint.or_else(|| {
                        let cursor = input::radius_cursor(&self.player, &self.mode)?;
                        let radar = self.terrain.radar.as_ref();
                        let at = match scene::radar_look(&self.player, radar, self.cursor) {
                            Some([x, y]) => {
                                let core = self.player.world.core();
                                let z = core
                                    .terrain()
                                    .and_then(|t| t.sample(x, y).ok())
                                    .map_or(0.0, |s| s.height);
                                [x, y, z]
                            }
                            None => input::ground(&self.terrain, &self.player, self.cursor)?,
                        };
                        Some((cursor, at, None))
                    });
                    // The logic's decals (Spectre targeting, payload delivery, stealth
                    // detector grids), each only for its owner when
                    // OnlyVisibleToOwningPlayer.
                    let core = self.player.world.core();
                    let logic = core
                        .radius_decals()
                        .into_iter()
                        .filter(|d| !d.template.owner_only || self.player.local == Some(d.owner));
                    let logic = logic.map(|d| {
                        let fade = d.opacity.or_else(|| {
                            let [min, max] = d.template.opacity;
                            d.frame
                                .map(|f| particles::throb(f, min, max, d.template.throb))
                        });
                        ((d.template, d.radius, d.owner), d.position, fade)
                    });
                    for ((decal, radius, owner), at, fade) in logic.chain(shown) {
                        let [min, max] = decal.opacity;
                        let alpha = fade.unwrap_or_else(|| {
                            particles::throb(core.tick(), min, max, decal.throb)
                        });
                        let height = |x: f32, y: f32| {
                            core.terrain()
                                .and_then(|t| t.sample(x, y).ok())
                                .map_or(at[2], |s| s.height)
                        };
                        let rgb = decal.color.map_or_else(
                            || presentation::house(&self.player, owner),
                            |c| c.map(|v| v as f32 / 255.0),
                        );
                        particles::radius_decal(
                            &decal.texture,
                            decal.additive,
                            at,
                            radius,
                            particles::decal_color(rgb, alpha, decal.additive),
                            height,
                            terrain::FOOT + 0.5,
                            &mut vertices,
                            &mut batches,
                        );
                    }
                    for id in input::selection(&self.player) {
                        let path = terrain::selection_path(&self.player, self.waypoint_mode, id);
                        if let Some((points, _)) = path {
                            particles::segmented_line(
                                &points,
                                &particles::LineStyle::waypoint(),
                                eye,
                                terrain::FOOT,
                                &mut vertices,
                                &mut batches,
                            );
                        }
                    }
                    // W3DParticleSystemManager::doParticles draws the weather after the
                    // particle systems, unless SHOW_WEATHER hid it.
                    if let Some(p) = &self.player.particles
                        && (self.player.world.core().script_engine())
                            .and_then(|e| e.presentation.weather)
                            .unwrap_or(true)
                    {
                        p.lib.snow.geometry(
                            self.player.world.tick(),
                            &self.terrain.camera,
                            &mut vertices,
                            &mut batches,
                        );
                    }
                    // m_useHeatEffects: the heat smudges after everything else.
                    if self.display_settings.heat_effects
                        && let Some(p) = &mut self.player.particles
                    {
                        particles::smudges(
                            p,
                            &self.terrain.camera,
                            terrain::FOOT,
                            &mut vertices,
                            &mut batches,
                        );
                    }
                    self.laps.lap("decals");
                    let mut frame = self.terrain.frame(&self.player, &instances, &extra);
                    frame.particles = (&vertices, &batches);
                    self.laps.lap("frame");
                    let drawn = renderer.draw(&canvas, Some((&self.terrain.camera, frame)));
                    self.laps.lap_parts("draw", &mut renderer.laps);
                    save_capture(renderer);
                    match drawn {
                        // The next frame follows at once; presenting paces it to the
                        // display (Fifo; Wayland frame callbacks), not a timer beating
                        // against vsync. Frames not shown fall back to the 16 ms timer.
                        Ok(true) => {
                            if let Some(window) = &self.window {
                                window.request_redraw();
                            }
                        }
                        Ok(false) => {}
                        Err(error) => self.fail(event_loop, error),
                    }
                }
                let p = &mut self.player;
                let (systems, particles) = p.particles.as_ref().map_or((0, 0), |s| {
                    let n = s.systems.iter().map(|e| e.particles.len()).sum();
                    (s.systems.len(), n)
                });
                let frame = perf::Frame {
                    tick: p.world.tick(),
                    ticks: std::mem::take(&mut p.stepped),
                    worst_step: std::mem::take(&mut p.worst_step),
                    objects: p.world.core().objects().count(),
                    particles,
                    systems,
                };
                self.perf.frame(now, &mut self.laps, &mut p.laps, frame);
            }
            _ => {}
        }
    }
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.event_time();
        // MSG_CLEAR_GAME_DATA: the end-of-game window's timer ran out, or a replay
        // reached its recorded last frame (stopPlayback).
        if (self.player.world.core().script_engine()).is_some_and(|e| e.ending.game_over())
            || (self.no_save() && self.player.finished())
        {
            self.exit = true;
        }
        // Every 10 s of game time the session is rewritten.
        if self.player.world.tick() >= self.saved + 300 {
            self.save_session();
        }
        let now = Instant::now();
        if now >= self.next_redraw {
            if let Some(window) = &self.window
                && window.inner_size().width > 0
                && window.inner_size().height > 0
            {
                window.request_redraw();
            }
            self.next_redraw = now + Duration::from_millis(16);
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(self.next_redraw));
        self.wait_start = Some(Instant::now());
    }
    fn new_events(&mut self, _event_loop: &ActiveEventLoop, _cause: StartCause) {
        if let Some(start) = self.wait_start.take() {
            self.laps.add("idle", start.elapsed());
        }
    }
}
/// `triggerDoubleClickAttackMoveGuardHint`'s timer.
const GUARD_HINT_FRAMES: u32 = 11;
/// The key's lowercase letter.
/// The four control group meta events of a digit.
#[derive(Clone, Copy, PartialEq, Eq)]
enum GroupKey {
    Create,
    Select,
    Add,
    View,
}
fn letter(code: KeyCode) -> Option<char> {
    use KeyCode::*;
    const KEYS: [KeyCode; 26] = [
        KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM, KeyN, KeyO,
        KeyP, KeyQ, KeyR, KeyS, KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ,
    ];
    let index = KEYS.iter().position(|&k| k == code)?;
    Some((b'a' + index as u8) as char)
}
fn main() -> Result<(), Box<dyn Error>> {
    execute(Args::parse(), &mut rgenerals_scenario::Session::default())
}

/// The scenario's map, its units' shared model and their condition-driven clips.
/// `inspect` also hashes every sampled pose for headless tests.
#[cfg(test)]
fn prepare(
    vfs: &rgenerals_assets::vfs::VirtualFileSystem,
    path: &std::path::Path,
    inspect: bool,
) -> Result<(Playback, terrain::View), Box<dyn Error>> {
    let scenario = serde_json::from_slice(&std::fs::read(path)?)?;
    prepare_value(vfs, scenario, &path.display().to_string(), inspect)
}
/// Each loaded model's behind-building role: the template its unit key names
/// (before any `:` variant suffix), and the shared primary model's first unit.
fn occlusion_roles(
    player: &Playback,
    view: &terrain::View,
) -> std::collections::HashMap<String, u32> {
    let role = |unit: &str| {
        let name = unit.split(':').next().unwrap_or(unit);
        player
            .templates
            .iter()
            .find(|t| t.name == name)
            .map_or(0, terrain::template_occlusion)
    };
    let units = view.static_models.iter().map(|m| m.unit.as_str());
    let primary = view.primary_units.iter().flatten().map(String::as_str);
    units
        .chain(primary)
        .map(|u| (u.to_owned(), role(u)))
        .collect()
}
#[cfg(test)]
fn prepare_value(
    vfs: &rgenerals_assets::vfs::VirtualFileSystem,
    scenario: serde_json::Value,
    name: &str,
    inspect: bool,
) -> Result<(Playback, terrain::View), Box<dyn Error>> {
    prepare_reporting(vfs, scenario, name, inspect, &|_| {})
}
/// `prepare_value` reporting its load steps (`progress`, GameLogic's LoadProgress).
fn prepare_reporting(
    vfs: &rgenerals_assets::vfs::VirtualFileSystem,
    scenario: serde_json::Value,
    name: &str,
    inspect: bool,
    progress: &dyn Fn(i32),
) -> Result<(Playback, terrain::View), Box<dyn Error>> {
    // The lobby's local slot: a replay's camera starts at the recorded player's spot.
    let replay = scenario.get("replay") == Some(&serde_json::Value::Bool(true));
    let lobby_local = scenario.pointer("/skirmish/local").and_then(|l| l.as_u64());
    let prepared = rgenerals_scenario::load_value(vfs, scenario)?;
    // The map, its sides and its objects stand; the original's drawables load their
    // models in its object loop, from LOAD_PROGRESS_LOOP_ALL_THE_FREAKN_OBJECTS on
    // (`load_ticking` advances it).
    progress(LOAD_PROGRESS_LOOP_ALL_THE_FREAKN_OBJECTS);
    let map = prepared.map.clone().ok_or_else(|| {
        format!("{name} has no map and is headless-only; run it with `rgenerals-cli sim run`")
    })?;
    // The shared model is the Ranger skin when any loaded template animates with it
    // (also one created only during play), else the first presented template whose W3D
    // model loads; other templates draw as static bind poses. A presented template
    // without a draw, or any template whose model fails to load, stops the game client.
    let mut order: Vec<usize> = vec![];
    {
        let core = prepared.initial.core();
        for a in prepared
            .initial
            .actors()
            .iter()
            .filter(|a| presentation::presented(core, a))
        {
            let t = core.object(a.id).unwrap().template;
            if !order.contains(&t) {
                order.push(t);
            }
        }
    }
    let mut animated = animated_templates(&prepared.templates, &order);
    if let Some(&first) = animated.first() {
        order.retain(|&t| t != first);
        order.insert(0, first);
    }
    let mut drawable = vec![];
    for &t in &order {
        let template = &prepared.templates[t];
        let draw = template.draw.as_ref().ok_or_else(|| {
            format!(
                "{} has no supported draw module (W3DModelDraw family)",
                template.name
            )
        })?;
        // A model the original draws nothing for (missing, or an empty HLOD) leaves
        // the unit undrawn.
        let path = format!("art/w3d/{}.w3d", draw.model.to_ascii_lowercase());
        match rgenerals_assets::w3d::load(vfs, &path) {
            Err(e) if rgenerals_assets::w3d::absent_in_original(&e) => continue,
            _ => drawable.push((t, load_model(vfs, template, draw)?)),
        }
    }
    if drawable.is_empty() {
        return Err("the scenario presents no unit".into());
    }
    let (primary_template, model) = drawable.remove(0);
    if animated.first() != Some(&primary_template) {
        animated = vec![primary_template];
    }
    drawable.retain(|(t, _)| !animated.contains(t));
    let mut player = Playback::new(prepared, inspect);
    let core = player.world.core();
    let obstacles = core.pathfinder().map(|f| f.obstacles());
    let mut view = terrain::View::new(rgenerals_assets::map::load(vfs, &map)?, Some(model));
    for (t, model) in drawable {
        let plan = model::prepare(&model);
        view.static_models.push(terrain::StaticModel {
            unit: player.templates[t].name.clone(),
            model,
            plan,
            anim: None,
        });
    }
    view.set_primary_units(
        animated
            .iter()
            .map(|&t| player.templates[t].name.clone())
            .collect(),
    );
    let mut focus = presentation::positions(&player).unwrap_or_default();
    // startNewGame: the camera looks at the local slot's start spot, which is an
    // observer's given spot, or in a replay the recorded player's.
    let observer_start = (player.seats.iter())
        .find(|s| {
            Some(u64::from(s.player)) == lobby_local
                && (replay || s.template == rgenerals_scenario::lobby::OBSERVER)
        })
        .and_then(|s| (player.world.core()).named_waypoint(&format!("Player_{}_Start", s.start)));
    if let Some([x, y]) = observer_start {
        focus.insert(0, [x, y, 0.0]);
    }
    // Structures placed and units produced during the run (recorded commands or the
    // skirmish AI) appear mid-run: every other loaded template with a draw is a
    // static model.
    for record in player.world.core().messages() {
        if let rgenerals_sim::objects::Message::DozerConstruct { position, .. } = &record.message {
            focus.push(*position);
        }
    }
    let pending: Vec<usize> = (0..player.templates.len())
        .filter(|&t| {
            !animated.contains(&t)
                && !view
                    .static_models
                    .iter()
                    .any(|m| m.unit == player.templates[t].name)
                && player.templates[t].draw.is_some()
        })
        .collect();
    for t in pending {
        let template = &player.templates[t];
        let draw = template.draw.as_ref().unwrap();
        // Templates that may appear later: a model that cannot load just stays undrawn,
        // silently where the original draws nothing either.
        let path = format!("art/w3d/{}.w3d", draw.model.to_ascii_lowercase());
        let model = match rgenerals_assets::w3d::load(vfs, &path) {
            Ok(model) => model,
            Err(error) => {
                if !rgenerals_assets::w3d::absent_in_original(&error) {
                    crate::report!(
                        "not drawn: {}: model {}: {error}",
                        template.name,
                        draw.model
                    );
                }
                continue;
            }
        };
        let plan = model::prepare(&model);
        view.static_models.push(terrain::StaticModel {
            unit: template.name.clone(),
            model,
            plan,
            anim: None,
        });
    }
    // Every ConditionState model other than the default (findBestInfo picks one),
    // loaded on every core.
    let mut wanted: Vec<(String, String)> = vec![];
    for template in player.templates.iter() {
        let Some(draw) = &template.draw else { continue };
        for name in draw
            .condition_models
            .iter()
            .chain(&draw.transitions)
            .map(|c| &c.model)
        {
            if name.is_empty() || name.eq_ignore_ascii_case(&draw.model) {
                continue;
            }
            let key = terrain::condition_key(&template.name, name);
            if view.static_models.iter().any(|m| m.unit == key)
                || wanted.iter().any(|(k, _)| *k == key)
            {
                continue;
            }
            wanted.push((key, format!("art/w3d/{}.w3d", name.to_ascii_lowercase())));
        }
    }
    let loaded = par_map(&wanted, |(_, path)| {
        let model = rgenerals_assets::w3d::load(vfs, path).ok()?;
        let plan = model::prepare(&model);
        Some((model, plan))
    });
    for ((key, _), loaded) in wanted.into_iter().zip(loaded) {
        if let Some((model, plan)) = loaded {
            view.static_models.push(terrain::StaticModel {
                unit: key,
                model,
                plan,
                anim: None,
            });
        }
    }
    if let Ok(model) = rgenerals_assets::w3d::load(vfs, "art/w3d/scmnode.w3d") {
        let plan = model::prepare(&model);
        view.static_models.push(terrain::StaticModel {
            unit: terrain::WAYPOINT_NODE.into(),
            model,
            plan,
            anim: None,
        });
    }
    // GarrisonContain's GarrisonGun drawable: each draw module's default and
    // FIRING_A models.
    let guns: std::collections::BTreeSet<String> = (player.control_bar.garrison_gun.iter())
        .flat_map(|d| [false, true].map(|firing| terrain::garrison_gun_model(d, firing)))
        .flatten()
        .collect();
    for key in guns {
        let name = key.split_once(':').map_or("", |(_, n)| n);
        if let Ok(model) = rgenerals_assets::w3d::load(vfs, &format!("art/w3d/{name}.w3d")) {
            let plan = model::prepare(&model);
            view.static_models.push(terrain::StaticModel {
                unit: key,
                model,
                plan,
                anim: None,
            });
        }
    }
    // RallyPointMarker: SCMRally with its looping SCMRally clip, one pose per frame.
    if let Ok(model) = rgenerals_assets::w3d::load(vfs, "art/w3d/scmrally.w3d") {
        let plan = model::prepare(&model);
        let clip = "SCMRally.SCMRally";
        let frames = rifle::clip_path(clip)
            .ok()
            .and_then(|path| rgenerals_assets::w3d::animation::load(vfs, &path, &model).ok())
            .map_or(1, |a| {
                (a.clip.frame_count * 30 / a.clip.frame_rate.max(1)).max(1)
            });
        for frame in 0..frames {
            let Ok(copy) = rgenerals_assets::w3d::load(vfs, "art/w3d/scmrally.w3d") else {
                break;
            };
            let plan = posed(vfs, &model, &plan, clip, Some(frame)).unwrap_or(plan.clone());
            view.static_models.push(terrain::StaticModel {
                unit: format!("{}:{frame}", terrain::RALLY_MARKER),
                model: copy,
                plan,
                anim: None,
            });
        }
        view.rally_frames = frames;
    }
    // GlobalData MoveHintName with its same-named clip, one pose per shown frame.
    if let Some(name) = &player.control_bar.move_hint {
        let path = format!("art/w3d/{}.w3d", name.to_ascii_lowercase());
        if let Ok(model) = rgenerals_assets::w3d::load(vfs, &path) {
            let plan = model::prepare(&model);
            let clip = format!("{name}.{name}");
            for frame in 0..=terrain::MOVE_HINT_FRAMES {
                let Ok(copy) = rgenerals_assets::w3d::load(vfs, &path) else {
                    break;
                };
                let plan = posed(vfs, &model, &plan, &clip, Some(frame)).unwrap_or(plan.clone());
                view.static_models.push(terrain::StaticModel {
                    unit: format!("{}:{frame}", terrain::MOVE_HINT),
                    model: copy,
                    plan,
                    anim: None,
                });
            }
        }
    }
    let debris: Vec<String> = player.world.core().debris_models().into_iter().collect();
    for name in debris {
        let loaded =
            rgenerals_assets::w3d::load(vfs, &format!("art/w3d/{}.w3d", name.to_ascii_lowercase()))
                .ok();
        if let Some(model) = loaded {
            let plan = model::prepare(&model);
            view.static_models.push(terrain::StaticModel {
                unit: format!("GenericDebris:{name}"),
                model,
                plan,
                anim: None,
            });
        }
    }
    let core = player.world.core();
    let boundary = core.terrain().map_or(0, |t| t.info().active_boundary);
    // Water.h's default when Water.ini omits it.
    let water = player.control_bar.radar_water.unwrap_or([140, 140, 255]);
    let bridges = radar::working_bridges(core, &player.control_bar.radar_bridges);
    view.radar = radar::Radar::new(&view.map, boundary, water, None, &bridges)
        .map_err(|e| crate::report!("radar terrain: {e}"))
        .ok();
    (view.radar_water, view.radar_boundary) = (water, boundary);
    view.radar_bridges = core.working_bridges();
    let image = view.radar.as_ref().map(|r| r.rgba.as_slice());
    view.art = ui_art::Art::load(vfs, &player.control_bar, image)?;
    let camera = player.control_bar.camera;
    // Recolored texture layers: the stock multiplayer colors plus every color this
    // game's players wear (map sides' own and night colors).
    // The scripts' NAMED_CUSTOM_COLOR colors join them.
    let bar = &player.control_bar;
    view.house_colors = vec![];
    let custom: Vec<[i32; 3]> = core
        .script_engine()
        .map(|e| {
            e.lists
                .iter()
                .flat_map(|l| {
                    l.scripts
                        .iter()
                        .chain(l.groups.iter().flat_map(|g| &g.scripts))
                })
                .flat_map(|s| s.actions.iter().chain(&s.false_actions))
                .filter_map(|a| match a {
                    rgenerals_sim::scripts::Action::NamedCustomColor { color, .. }
                        if *color != 0 =>
                    {
                        Some([16, 8, 0].map(|s| (color >> s) & 0xff))
                    }
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default();
    for c in bar
        .multiplayer_colors
        .values()
        .chain(bar.house_colors.values())
        .chain(bar.night_house_colors.values())
        .chain(&custom)
    {
        let c = c.map(|v| v as f32 / 255.0);
        if !view.house_colors.contains(&c) {
            view.house_colors.push(c);
        }
    }
    view.stock_camera = (camera[0] > 0.0 && camera[2] > 0.0).then_some(camera);
    load_auxiliary_models(vfs, &player, &mut view)?;
    view.inspect = inspect;
    view.update_fog(&player);
    attach_model_states(vfs, &mut player, &mut view);
    view.enable_pathfind_grid()?;
    if let Some(cells) = &obstacles {
        view.show_obstacles(cells);
    }
    view.update_actor_poses(&player)?;
    view.camera.control = player.control_bar.camera_control;
    view.camera.set_terrain(player.world.core().terrain_arc());
    view.focus_positions(&focus);
    view.occlusion = occlusion_roles(&player, &view);
    Ok((player, view))
}

fn auxiliary_draw<'a>(
    bar: &'a rgenerals_scenario::templates::ControlBar,
    key: &str,
) -> Option<&'a rgenerals_sim::objects::DrawData> {
    let (unit, module) = key.split_once(':')?;
    if module == "SCAFFOLD" {
        return bar.scaffolds.get(unit);
    }
    let index: usize = module.strip_prefix("DRAW")?.parse().ok()?;
    bar.additional_draws.get(unit)?.get(index)
}
fn load_auxiliary_models(
    vfs: &rgenerals_assets::vfs::VirtualFileSystem,
    player: &Playback,
    view: &mut terrain::View,
) -> Result<(), String> {
    // Scaffolds are independent W3DModelDraw modules, including their invisible
    // default, awaiting/partial/sold states and keyed erection/teardown clips.
    let scaffolds = player
        .control_bar
        .scaffolds
        .iter()
        .map(|(unit, draw)| (format!("{unit}:SCAFFOLD"), draw));
    let additional = player
        .control_bar
        .additional_draws
        .iter()
        .flat_map(|(unit, draws)| {
            draws
                .iter()
                .enumerate()
                .map(move |(i, draw)| (format!("{unit}:DRAW{i}"), draw))
        });
    for (key, draw) in scaffolds.chain(additional) {
        let names: std::collections::BTreeSet<_> = draw
            .condition_models
            .iter()
            .chain(&draw.transitions)
            .map(|s| s.model.to_ascii_lowercase())
            .filter(|n| !n.is_empty())
            .collect();
        for name in names {
            let path = format!("art/w3d/{name}.w3d");
            // W3DModelDraw::setModelState keeps a null render object for a missing
            // model (release builds only assert), so that state draws nothing: stock
            // GLAVehicleCombatBike's RIDER5 states name an absent UITer_Local_SKN.
            // A model with nothing visible (a mod's empty HLOD) draws nothing too.
            let model = match rgenerals_assets::w3d::load(vfs, &path) {
                Ok(model) => model,
                Err(e) if rgenerals_assets::w3d::absent_in_original(&e) => continue,
                Err(e) => return Err(format!("{key}: {name}: {e}")),
            };
            let plan = model::prepare(&model);
            view.static_models.push(terrain::StaticModel {
                unit: if name.eq_ignore_ascii_case(&draw.model) {
                    key.clone()
                } else {
                    terrain::condition_key(&key, &name)
                },
                model,
                plan,
                anim: None,
            });
        }
    }
    Ok(())
}

/// Load each state's clips against its own model; every actor keeps its own
/// condition state and pose independently of the authoritative simulation.
fn attach_model_states(
    vfs: &rgenerals_assets::vfs::VirtualFileSystem,
    player: &mut Playback,
    view: &mut terrain::View,
) {
    let templates = player.templates.clone();
    let mut metrics: std::collections::BTreeMap<
        String,
        std::collections::BTreeMap<String, draw_state::Metrics>,
    > = Default::default();
    let upgrade_visibility = |unit: &str| {
        let parent = unit.split(':').next().unwrap_or(unit);
        templates
            .iter()
            .find(|t| t.name == parent)
            .is_some_and(|t| {
                t.modules.iter().any(|m| {
                    matches!(
                        m.data,
                        rgenerals_sim::objects::ModuleData::Upgrade {
                            effect: rgenerals_sim::upgrade::Effect::SubObjects { .. },
                            ..
                        }
                    )
                })
            })
    };
    // W3DDebrisDraw's AnimationSets, one synthetic draw per animated model.
    let debris: std::collections::BTreeMap<String, _> = (player.world.core())
        .debris_anim_sets()
        .into_iter()
        .filter(|(_, sets)| !sets.is_empty())
        .map(|(model, sets)| {
            let draw = draw_state::debris::draw(&model, &sets);
            (format!("GenericDebris:{model}"), (model, sets, draw))
        })
        .collect();
    let mut treads: std::collections::BTreeMap<String, _> = Default::default();
    for m in &mut view.static_models {
        let unit = m.unit.split(":@").next().unwrap_or(&m.unit);
        let draw = auxiliary_draw(&player.control_bar, unit)
            .or_else(|| debris.get(unit).map(|(_, _, d)| d))
            .or_else(|| {
                templates
                    .iter()
                    .find(|t| t.name == unit)
                    .and_then(|t| t.draw.as_ref())
            });
        let Some(draw) = draw else { continue };
        // W3DTankDraw::updateTreadObjects stops the treads' own scrolling.
        if let Some(
            rgenerals_sim::objects::DrawVehicle::Tank(tank)
            | rgenerals_sim::objects::DrawVehicle::TankTruck(_, tank),
        ) = &draw.vehicle
            && tank.rate != 0.0
        {
            let found = draw_state::vehicle::treads(&m.model);
            for t in &found {
                model::stop_scrolling(&mut m.plan, t.mesh);
            }
            treads
                .entry(unit.to_owned())
                .or_insert_with(std::collections::BTreeMap::new)
                .insert(
                    m.unit
                        .split_once(":@")
                        .map_or_else(|| draw.model.to_ascii_lowercase(), |(_, n)| n.to_owned()),
                    found,
                );
        }
        m.anim = prepare_model_anim(
            vfs,
            &m.model,
            draw,
            metrics.entry(unit.into()).or_default(),
            upgrade_visibility(unit),
        );
    }
    if let (Some(units), Some(model)) = (&view.primary_units, &view.model) {
        for unit in units {
            let Some(draw) = templates
                .iter()
                .find(|t| &t.name == unit)
                .and_then(|t| t.draw.as_ref())
            else {
                continue;
            };
            if let Some(anim) = prepare_model_anim(
                vfs,
                model,
                draw,
                metrics.entry(unit.clone()).or_default(),
                upgrade_visibility(unit),
            ) {
                if let Some(primary) = &mut view.primary_anim {
                    primary.clips.extend(anim.clips);
                } else {
                    view.primary_anim = Some(anim);
                }
            }
        }
    }
    let night = view.night();
    let inputs = draw_state::Inputs::new(&player.world, player.local, &player.sway);
    for (unit, metrics) in metrics {
        let parent = unit.split(':').next().unwrap_or(&unit);
        let indices: Vec<_> = (0..templates.len())
            .filter(|&t| templates[t].name == parent)
            .collect();
        let animated = debris.get(&unit);
        let draw = auxiliary_draw(&player.control_bar, &unit)
            .cloned()
            .or_else(|| animated.map(|(_, _, d)| d.clone()))
            .unwrap_or_else(|| templates[indices[0]].draw.clone().unwrap());
        let supply_bones = draw.supply_bone_prefix.as_ref().map_or(0, |prefix| {
            view.static_models
                .iter()
                .find(|m| m.unit == unit)
                .map_or(0, |m| draw_state::count_bones(&m.model, prefix))
        });
        let attach_offset = draw
            .attach_to_bone
            .as_deref()
            .map(|bone| attach_offset(vfs, player, parent, bone));
        let mut binding = draw_state::Binding::new(draw, metrics, indices, night);
        binding.attach_offset = attach_offset;
        binding.snow = view.snow();
        binding.supply_bones = supply_bones;
        binding.treads = treads.remove(&unit).unwrap_or_default();
        if let Some((model, sets, _)) = animated {
            binding.debris = Some(model.clone());
            binding.debris_sets = sets.clone();
        }
        binding.step(&player.world, &inputs);
        player.bind(unit, binding);
    }
}
/// `W3DModelDrawModuleData::getAttachToDrawableBoneOffset`: `Drawable::
/// getPristineBonePositions` over the drawable's modules in order (each default
/// model's pristine bones), zero when none has the bone.
fn attach_offset(
    vfs: &rgenerals_assets::vfs::VirtualFileSystem,
    player: &Playback,
    unit: &str,
    bone: &str,
) -> [f32; 3] {
    let first = player.template(unit).and_then(|t| t.draw.as_ref());
    let further = player.control_bar.additional_draws.get(unit);
    first
        .into_iter()
        .chain(further.into_iter().flatten())
        .find_map(|d| {
            let path = format!("art/w3d/{}.w3d", d.model.to_ascii_lowercase());
            rgenerals_assets::w3d::pristine_bones(vfs, &path)
                .ok()?
                .into_iter()
                .find(|(name, _)| name == bone)
                .map(|(_, at)| at)
        })
        .unwrap_or_default()
}
fn prepare_model_anim(
    vfs: &rgenerals_assets::vfs::VirtualFileSystem,
    model: &rgenerals_assets::w3d::LoadedModel,
    draw: &rgenerals_sim::objects::DrawData,
    metrics: &mut std::collections::BTreeMap<String, draw_state::Metrics>,
    upgrade_visibility: bool,
) -> Option<terrain::ModelAnim> {
    let mut clips = std::collections::BTreeMap::new();
    let mut attempted = std::collections::BTreeSet::new();
    for state in draw.condition_models.iter().chain(&draw.transitions) {
        if !state.model.eq_ignore_ascii_case(&model.name) {
            continue;
        }
        for animation in &state.animations {
            if !attempted.insert(animation.name.clone()) {
                continue;
            }
            let loaded = rifle::clip_path(&animation.name)
                .and_then(|path| rgenerals_assets::w3d::animation::load(vfs, &path, model));
            match loaded {
                Ok(clip) => {
                    metrics.insert(
                        animation.name.clone(),
                        draw_state::Metrics {
                            fps: clip.clip.frame_rate,
                            frames: clip.clip.frame_count,
                        },
                    );
                    clips.insert(animation.name.clone(), clip);
                }
                Err(error) if rgenerals_assets::w3d::absent_in_original(&error) => {}
                Err(error) => {
                    crate::report!("not animated: {} {}: {error}", model.name, animation.name)
                }
            }
        }
    }
    // Each state's own turret bones (handleClientTurretPositioning reads m_curState).
    let turrets: Vec<_> = draw
        .condition_models
        .iter()
        .chain(&draw.transitions)
        .map(|s| terrain::TurretPose::new(s, model))
        .collect();
    // A bind-pose model with visibility also needs one vertex region per actor.
    // W3DSupplyDraw's crate piles have more meshes than an instance hide mask.
    let needs_pose = draw.projectile_feedback.iter().any(|enabled| *enabled)
        || upgrade_visibility
        || draw.supply_bone_prefix.is_some()
        || draw.vehicle.is_some()
        || turrets.iter().any(Option::is_some)
        || draw
            .condition_models
            .iter()
            .chain(&draw.transitions)
            .any(|s| {
                !s.animations.is_empty()
                    || !s.hide_show.is_empty()
                    || s.muzzle.iter().chain(&s.recoil).any(|n| !n.is_empty())
            });
    if !needs_pose {
        return None;
    }
    let bind = rgenerals_assets::w3d::animation::bind_clip(model).ok()?;
    Some(terrain::ModelAnim::new(clips, bind, turrets))
}

/// A template's W3D model; a failure names the template and model.
fn load_model(
    vfs: &rgenerals_assets::vfs::VirtualFileSystem,
    template: &rgenerals_sim::objects::ThingTemplate,
    draw: &rgenerals_sim::objects::DrawData,
) -> Result<rgenerals_assets::w3d::LoadedModel, String> {
    rgenerals_assets::w3d::load(
        vfs,
        &format!("art/w3d/{}.w3d", draw.model.to_ascii_lowercase()),
    )
    .map_err(|e| format!("{}: model {} does not load: {e}", template.name, draw.model))
}
/// The Ranger skin's templates: the first presented one drawing `AIRngr_SKN` with an
/// animation (else the first loaded one), then every loaded template with the same
/// draw data, since they share its model and clips.
fn animated_templates(
    templates: &[rgenerals_sim::objects::ThingTemplate],
    order: &[usize],
) -> Vec<usize> {
    let ranger = |t: usize| {
        templates[t].draw.as_ref().is_some_and(|d| {
            d.model.eq_ignore_ascii_case("AIRngr_SKN")
                && (d.primary_animation.is_some()
                    || d.moving_animation.is_some()
                    || d.dying_animation.is_some())
        })
    };
    let Some(first) = order
        .iter()
        .copied()
        .chain(0..templates.len())
        .find(|&t| ranger(t))
    else {
        return vec![];
    };
    let mut animated = vec![first];
    animated.extend(
        (0..templates.len()).filter(|&t| t != first && templates[t].draw == templates[first].draw),
    );
    animated
}

/// W3DBridgeBuffer::loadBridges' pristine bridges in one mesh, each with its
/// Roads.ini texture.
fn bridge_meshes(
    catalog: &rgenerals_assets::data::Catalog,
    vfs: &rgenerals_assets::vfs::VirtualFileSystem,
    map: &rgenerals_assets::map::HeightMap,
    ground: &dyn Fn(f32, f32) -> f32,
) -> terrain::Bridges {
    let mut mesh = rgenerals_scenario::bridge::Mesh::default();
    let mut draws = vec![];
    for (b, model) in rgenerals_scenario::bridge::load(catalog, vfs, &map.world.objects, ground) {
        let range = mesh.add(&b.layout, &model, b.info.from, b.info.to);
        let image = rgenerals_assets::texture::load_mipmapped(vfs, &b.template.textures[0])
            .ok()
            .map(|t| t.image);
        draws.push((range, image));
    }
    (mesh, draws)
}
/// The scenario prepared with everything the live game client presents (particles, roads,
/// trees, decals, shadows, tracks); shared by the game client and headless frame budgets.
#[cfg(test)]
fn present(
    vfs: &rgenerals_assets::vfs::VirtualFileSystem,
    path: &std::path::Path,
) -> Result<(Playback, terrain::View, rgenerals_assets::data::Catalog), Box<dyn Error>> {
    let scenario = serde_json::from_slice(&std::fs::read(path)?)?;
    present_value(vfs, scenario, &path.display().to_string(), &|_| {})
}
/// GameData `ShellMapName` and its GAME_SHELL scenario: the map's own sides, teams,
/// scripts and objects, with the detail settings' trees and fluff (not multiplayer).
fn shell_map(
    catalog: &rgenerals_assets::data::Catalog,
    display: &display::Settings,
) -> Option<(String, serde_json::Value)> {
    let name = catalog
        .of_kind("GameData")
        .flat_map(|b| &b.fields)
        .filter(|e| e.token == "ShellMapName")
        .last()
        .and_then(|e| match &e.value {
            rgenerals_assets::data::Value::Str(name) => Some(name.clone()),
            _ => None,
        })?;
    let map = name.replace('\\', "/").to_ascii_lowercase();
    let source = serde_json::json!({
        "schema_version": 2, "rules": rgenerals_sim::RULES,
        "seed": 1, "tick_limit": 1_000_000,
        "terrain": {"map": map, "active_boundary": 0},
        "objects": [], "messages": [], "map_objects": true, "map_sides": true,
        "map_props": rgenerals_scenario::map_objects::MapProps::single_player(
            display.trees, display.level, display.shadow_volumes),
    });
    Some((name, source))
}
/// A scenario's world as `present_value` prepares it.
type Built = (Playback, terrain::View, rgenerals_assets::data::Catalog);
/// The loader thread's work: the shell map at the display settings, or a game's
/// scenario under its name.
enum Job {
    ShellMap(display::Settings),
    Game(serde_json::Value, String),
}
enum Loaded {
    ShellMap(Result<Option<(String, serde_json::Value, Built)>, String>),
    /// A load step of the game being built.
    Progress(i32),
    Game(Result<Built, String>),
}
/// The host's ends of the loader thread's channels.
struct Loader {
    jobs: mpsc::Sender<Job>,
    loaded: mpsc::Receiver<Loaded>,
}
fn load(
    vfs: &rgenerals_assets::vfs::VirtualFileSystem,
    job: Job,
    progress: &dyn Fn(i32),
) -> Loaded {
    match job {
        Job::ShellMap(settings) => Loaded::ShellMap(
            (|| -> Result<_, Box<dyn Error>> {
                let catalog = rgenerals_assets::data::Catalog::load(vfs)?;
                let Some((name, source)) = shell_map(&catalog, &settings) else {
                    return Ok(None);
                };
                let built = present_value(vfs, source.clone(), &name, &|_| {})?;
                Ok(Some((name, source, built)))
            })()
            .map_err(|error| error.to_string()),
        ),
        Job::Game(source, name) => {
            Loaded::Game(present_value(vfs, source, &name, progress).map_err(|e| e.to_string()))
        }
    }
}
/// A game whose world the loader thread is building, with what its start needs.
struct Starting {
    source: serde_json::Value,
    name: String,
    path: PathBuf,
    saved: Option<String>,
    recorder: Recorder,
    fps: u32,
    campaign: Option<campaign::State>,
    failed: Failed,
}
/// Where a failed start returns: the lobby's Start, or a save's or replay's load.
#[derive(Clone, Copy)]
enum Failed {
    Start,
    Load,
}
/// `f` over `items` on every core, in the items' order (independent asset loads).
fn par_map<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads.min(items.len()))
            .map(|_| {
                scope.spawn(|| {
                    let mut done = vec![];
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(item) = items.get(i) else {
                            break done;
                        };
                        done.push((i, f(item)));
                    }
                })
            })
            .collect();
        let mut all: Vec<_> = workers
            .into_iter()
            .flat_map(|w| w.join().expect("asset load panicked"))
            .collect();
        all.sort_by_key(|(i, _)| *i);
        all.into_iter().map(|(_, r)| r).collect()
    })
}
/// GameLogic::startNewGame outside a multiplayer game: the camera looks at the map's
/// InitialCameraPosition waypoint.
/// GameLogic::startNewGame's camera for a map's InitialCameraPosition: lookAt, then
/// `initHeightForMap`, `setAngleAndPitchToDefault` and `setZoomToDefault`.
fn initial_camera(player: &Playback, view: &mut terrain::View) {
    if let Some(at) = player.world.core().named_waypoint("InitialCameraPosition") {
        view.reset_camera();
        view.camera.set_look_at(at);
        view.camera.init_height_for_map();
        view.camera.angle_to_default();
        view.camera.zoom_to_default();
    }
}
fn present_value(
    vfs: &rgenerals_assets::vfs::VirtualFileSystem,
    scenario: serde_json::Value,
    name: &str,
    progress: &dyn Fn(i32),
) -> Result<(Playback, terrain::View, rgenerals_assets::data::Catalog), Box<dyn Error>> {
    let map = scenario
        .pointer("/terrain/map")
        .and_then(|m| m.as_str())
        .map(str::to_owned);
    let (mut player, mut terrain) = prepare_reporting(vfs, scenario, name, false, progress)?;
    let mut catalog = rgenerals_assets::data::Catalog::load(vfs)?;
    if let Some(map) = &map {
        catalog.load_map_overrides(vfs, map)?;
    }
    let library = particles::Library::load(&catalog, &player.templates, vfs);
    terrain.particle_images = particles::load_textures(&library, vfs, &player.control_bar);
    terrain.scorch_image = rgenerals_assets::texture::load_mipmapped(vfs, scorch::TEXTURE)
        .ok()
        .map(|t| t.image);
    let mut particles = particles::Particles::new(Arc::new(library));
    particles.prepare_models(vfs, &player.model_states);
    (terrain.particle_images).extend(particles::images(vfs, particles.emitter_textures()));
    player.particles = Some(particles);
    // The templates whose drawables carry a SwayClientUpdate.
    if let Ok(things) = rgenerals_assets::data::Things::build(&catalog) {
        player.beacons.load_specs(&player.templates, &things);
        player.sway.swaying = player
            .templates
            .iter()
            .map(|t| {
                things.get(&t.name).is_some_and(|t| {
                    t.client_updates
                        .iter()
                        .any(|m| m.module.name == sway::UPDATE)
                })
            })
            .collect();
    }
    let core = player.world.core();
    let ground = |x: f32, y: f32| {
        core.terrain()
            .and_then(|t| t.sample(x, y).ok())
            .map_or(0.0, |s| s.height)
    };
    terrain.roads = road::load(&catalog, vfs, &terrain.map.terrain);
    let object_lights = terrain
        .map
        .terrain
        .world
        .lighting
        .as_ref()
        .and_then(|l| l.current())
        .map(|(_, objects)| *objects)
        .unwrap_or_default();
    terrain.forest = tree::Forest::load(
        &catalog,
        (&terrain.map.terrain.world.objects, player.map_props),
        &ground,
        object_lights,
        &mut |d| tree::load_type(vfs, d),
    );
    player.forest = terrain.forest.clone();
    terrain.props = prop::Props::load(
        &catalog,
        vfs,
        (&terrain.map.terrain.world.objects, player.map_props),
        &ground,
        (
            terrain
                .map
                .terrain
                .world
                .lighting
                .as_ref()
                .is_some_and(|l| l.time_of_day == 4),
            terrain.snow(),
        ),
    );
    player.props = terrain.props.clone();
    let overrides = water::map_overrides(vfs, &terrain.map.path);
    terrain.water = water::Water::load(&catalog, &overrides, vfs, &terrain.map.terrain);
    terrain.sky_box = water::sky_box(&catalog, &overrides, vfs);
    terrain.fog.levels = terrain::Fog::levels(&catalog);
    terrain.bridges = bridge_meshes(&catalog, vfs, &terrain.map.terrain, &ground);

    terrain.decals = decal::kinds(&catalog, &player.templates, &mut |model| {
        let m = rgenerals_assets::w3d::load(
            vfs,
            &format!("art/w3d/{}.w3d", model.to_ascii_lowercase()),
        )
        .ok()?;
        Some([
            m.bounds_max[0] - m.bounds_min[0],
            m.bounds_max[1] - m.bounds_min[1],
        ])
    });
    terrain.terrain_decal_sizes = decal::terrain_sizes(&catalog, &player.templates, &mut |model| {
        let m = rgenerals_assets::w3d::load(
            vfs,
            &format!("art/w3d/{}.w3d", model.to_ascii_lowercase()),
        )
        .ok()?;
        Some([
            m.bounds_max[0] - m.bounds_min[0],
            m.bounds_max[1] - m.bounds_min[1],
        ])
    });
    terrain.casters = shadow::casters(&catalog, &player.templates, &mut |model| {
        rgenerals_assets::w3d::load(vfs, &format!("art/w3d/{model}.w3d")).ok()
    });
    terrain.slot_casters = shadow::slot_casters(&terrain, &player.templates);
    let mut names: Vec<String> = terrain
        .decals
        .iter()
        .flatten()
        .map(|d| d.texture.clone())
        .collect();
    names.push("shadow.tga".into());
    names.extend(terrain_decal::Kind::ALL.map(|k| k.texture().to_owned()));
    for name in names {
        if let Ok(t) = rgenerals_assets::texture::load(vfs, &name) {
            terrain.decal_images.insert(name, t.image);
        }
    }
    player.tracks = tracks::Tracks::load(&catalog, &player.templates, &mut |model| {
        rgenerals_assets::w3d::pristine_bones(
            vfs,
            &format!("art/w3d/{}.w3d", model.to_ascii_lowercase()),
        )
        .unwrap_or_default()
    });
    for name in player.tracks.kinds.iter().flatten().map(|(t, _)| t.clone()) {
        if let Ok(t) = rgenerals_assets::texture::load_mipmapped(vfs, &name) {
            terrain.track_images.insert(name, t.image);
        }
    }
    if let Ok(t) = rgenerals_assets::texture::load(vfs, terrain::BIB_TEXTURE) {
        terrain
            .track_images
            .insert(terrain::BIB_TEXTURE.into(), t.image);
    }
    // WaterTracksRenderSystem::loadTracks: the map's `.wak` beside it.
    if let Some(stem) = map
        .as_deref()
        .and_then(|m| m.get(..m.len().saturating_sub(4)))
        && let Ok(bytes) = vfs.read(&format!("{stem}.wak"))
    {
        player.waves = waves::Waves::parse(&bytes);
        if !player.waves.is_empty()
            && let Ok(t) = rgenerals_assets::texture::load_mipmapped(vfs, waves::TEXTURE)
        {
            terrain.track_images.insert(waves::TEXTURE.into(), t.image);
        }
    }
    Ok((player, terrain, catalog))
}

/// Game client preferences live with local artifacts, never in the installed game.
/// `W3DDisplay::takeScreenShot`: the first free `sshotNNN.bmp`, counting from 1, as a
/// 24-bit bottom-up bitmap (under `artifacts/`, the game client's user data).
/// EditBeaconText's MAXLEN.
fn beacon_text_length(player: &playback::Playback) -> usize {
    let name = "ControlBar.wnd:EditBeaconText";
    (player.control_bar.windows.iter())
        .find(|w| w.name == name)
        .and_then(|w| w.data.iter().find(|(k, _)| k == "MAXLEN"))
        .map_or(64, |&(_, v)| v.max(0) as usize)
}
/// The frame F12 (CommandMap.ini's TAKE_SCREENSHOT, in the game and the shell) copied.
fn save_capture(renderer: &mut Renderer) {
    if let Some(shot) = renderer.captured.take() {
        match save_screenshot(shot) {
            Ok(path) => crate::report!("Screenshot: {}", path.display()),
            Err(error) => crate::report!("Screenshot: {error}"),
        }
    }
}
fn save_screenshot((width, height, rgb): (u32, u32, Vec<u8>)) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all("artifacts")?;
    let path = (1..)
        .map(|n| PathBuf::from(format!("artifacts/sshot{n:03}.bmp")))
        .find(|p| !p.exists())
        .unwrap();
    let row = (width * 3).div_ceil(4) * 4;
    let size = 54 + row * height;
    let mut bmp = Vec::with_capacity(size as usize);
    bmp.extend(b"BM");
    for v in [size, 0, 54, 40] {
        bmp.extend(v.to_le_bytes());
    }
    bmp.extend((width as i32).to_le_bytes());
    bmp.extend((height as i32).to_le_bytes());
    bmp.extend(1u16.to_le_bytes());
    bmp.extend(24u16.to_le_bytes());
    for v in [0u32, row * height, 2835, 2835, 0, 0] {
        bmp.extend(v.to_le_bytes());
    }
    for y in (0..height).rev() {
        let line = &rgb[(y * width * 3) as usize..][..(width * 3) as usize];
        for p in line.chunks(3) {
            bmp.extend([p[2], p[1], p[0]]);
        }
        bmp.resize(bmp.len() + (row - width * 3) as usize, 0);
    }
    std::fs::write(&path, bmp)?;
    Ok(path)
}
/// The mouse mode check boxes persist beside the audio options (`Options.ini`'s
/// UseAlternateMouse, Retaliation and UseDoubleClickAttackMove stay read-only).
const CONTROLS: &str = "artifacts/mouse-options.json";
/// The detail level, advanced display options, gamma and anti-aliasing persist beside
/// them (`Options.ini`'s StaticGameLOD and display keys stay read-only).
const DISPLAY: &str = "artifacts/display-options.json";
/// `MapCache::getUserMapDir`: the player's own maps, one `<name>/<name>.map` folder each.
const USER_MAP_DIR: &str = "artifacts/Maps";
/// A saved options file, else the defaults.
fn load_options<T: serde::de::DeserializeOwned + Default>(path: &str, what: &str) -> T {
    match std::fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_else(|error| {
            crate::report!("{what}: {error}");
            T::default()
        }),
        Err(error) => {
            if error.kind() != std::io::ErrorKind::NotFound {
                crate::report!("{what}: {error}");
            }
            T::default()
        }
    }
}
fn save_display(display: &display::Display) -> Result<(), Box<dyn Error>> {
    std::fs::create_dir_all("artifacts")?;
    std::fs::write(DISPLAY, serde_json::to_vec_pretty(display)?)?;
    Ok(())
}
/// The double click interval for selecting the same type and the guard click.
/// GameLogic.h's LoadProgress steps reached between this host's load stages.
const LOAD_PROGRESS_START: i32 = 0;
const LOAD_PROGRESS_LOOP_ALL_THE_FREAKN_OBJECTS: i32 = 21;
const LOAD_PROGRESS_MAX_ALL_THE_FREAKN_OBJECTS: i32 = 80;
const LOAD_PROGRESS_POST_INITIAL_NETWORK_BUILDINGS: i32 = 90;
const LOAD_PROGRESS_END: i32 = 100;
const DOUBLE_CLICK_MS: u64 = 400;
fn save_controls(controls: scene::Controls) -> Result<(), Box<dyn Error>> {
    std::fs::create_dir_all("artifacts")?;
    std::fs::write(CONTROLS, serde_json::to_vec_pretty(&controls)?)?;
    Ok(())
}
fn save_audio_preferences(values: [f32; 3]) -> Result<(), Box<dyn Error>> {
    std::fs::create_dir_all("artifacts")?;
    std::fs::write(
        "artifacts/audio-options.json",
        serde_json::to_vec_pretty(&values)?,
    )?;
    Ok(())
}

fn execute(args: Args, session: &mut rgenerals_scenario::Session) -> Result<(), Box<dyn Error>> {
    let mut install = rgenerals_assets::install::local()
        .ok_or("no game data; put it in assets/ZeroHour and assets/Generals")?
        .with_overrides()?;
    if let Some(path) = &args.mod_path {
        install = install.with_mod(path)?;
    }
    let _ = log::MOD.set(args.mod_path.clone());
    log::open_client(&args.export.with_file_name("client.log"));
    crate::report!(
        "rgenerals {}, mod {}",
        env!("CARGO_PKG_VERSION"),
        args.mod_path
            .as_deref()
            .map_or("none".into(), |p| p.display().to_string())
    );
    let vfs = session.mount_with_user_maps(&install, std::path::Path::new(USER_MAP_DIR))?;
    let controls: scene::Controls = load_options(CONTROLS, "Mouse options");
    let mut host = Host {
        vfs,
        export: args.export.clone(),
        paused: args.paused,
        shell: None,
        app: None,
        window: None,
        renderer: None,
        audio: None,
        cursors: None,
        controls,
        display: load_options(DISPLAY, "Display options"),
        last: Instant::now(),
        next_redraw: Instant::now(),
        error: None,
        backdrop: None,
        backdrop_tried: false,
        backdrop_loading: false,
        starting: None,
        network: None,
        loader: None,
    };
    // The original's `-file` starts straight in the game; otherwise the shell.
    match args.scenario {
        Some(path) => host.start_game(Start::Scenario(path), 30)?,
        None => {
            host.open_shell()?;
            if let Some(shell) = &mut host.shell {
                shell.play_intro(host.vfs);
            }
        }
    }
    // The loader thread builds the shell map's and games' worlds while the window
    // keeps answering the desktop and drawing the title or load screen.
    std::thread::scope(|scope| {
        let (jobs, inbox) = mpsc::channel::<Job>();
        let (outbox, loaded) = mpsc::channel();
        scope.spawn(move || {
            for job in inbox {
                if outbox.send(load_ticking(vfs, job, &outbox)).is_err() {
                    break;
                }
            }
        });
        host.loader = Some(Loader { jobs, loaded });
        let result = EventLoop::new().and_then(|event_loop| event_loop.run_app(&mut host));
        host.loader = None;
        result
    })?;
    if let Some(app) = &mut host.app {
        app.save_session();
        if let Some(error) = app.error.take() {
            host.error = Some(error);
        }
    }
    if let Some(error) = host.error {
        return Err(error.into());
    }
    Ok(())
}

/// `load` on the loader thread, sending its progress steps. From
/// LOAD_PROGRESS_LOOP_ALL_THE_FREAKN_OBJECTS the bar advances as the original's object
/// loop does: one step for every half second of loading, up to
/// LOAD_PROGRESS_MAX_ALL_THE_FREAKN_OBJECTS.
fn load_ticking(
    vfs: &rgenerals_assets::vfs::VirtualFileSystem,
    job: Job,
    outbox: &mpsc::Sender<Loaded>,
) -> Loaded {
    use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
    let (ticking, done) = (AtomicBool::new(false), AtomicBool::new(false));
    std::thread::scope(|scope| {
        let ticker = scope.spawn(|| {
            let mut step = LOAD_PROGRESS_LOOP_ALL_THE_FREAKN_OBJECTS;
            while !done.load(Relaxed) {
                std::thread::park_timeout(Duration::from_millis(500));
                if !done.load(Relaxed) && ticking.load(Relaxed) {
                    step = (step + 1).min(LOAD_PROGRESS_MAX_ALL_THE_FREAKN_OBJECTS);
                    drop(outbox.send(Loaded::Progress(step)));
                }
            }
        });
        let progress = |step| {
            ticking.store(step == LOAD_PROGRESS_LOOP_ALL_THE_FREAKN_OBJECTS, Relaxed);
            drop(outbox.send(Loaded::Progress(step)));
        };
        let loaded = load(vfs, job, &progress);
        done.store(true, Relaxed);
        ticker.thread().unpark();
        loaded
    })
}
/// What a game starts from: a scenario (the original's `-file`, or the lobby's), a
/// save (`doLoadGame`) or a replay (`RecorderClass::playbackFile`).
#[derive(Debug, Clone, PartialEq)]
enum Start {
    Scenario(PathBuf),
    Save(PathBuf),
    Replay(PathBuf),
}
/// TheRecorder's mode during a game.
#[derive(Debug, Clone, PartialEq)]
enum Recorder {
    /// RECORDERMODETYPE_NONE: a loaded save starts no recording (no MSG_NEW_GAME).
    None,
    /// RECORDERMODETYPE_RECORD: the game writes Last Replay.
    Record(persist::ReplayHeader),
    /// RECORDERMODETYPE_PLAYBACK of the replay file (GAME_REPLAY).
    Playback(PathBuf),
}
/// `startRecording`'s header for a new game of `source`.
fn replay_header(source: &serde_json::Value) -> persist::ReplayHeader {
    persist::ReplayHeader {
        start_time: persist::unix_now(),
        end_time: persist::unix_now(),
        frames: 0,
        time: persist::SaveDate::now(),
        version: persist::version(),
        map: persist::scenario_map(source),
        local: 0,
    }
}

/// The game client's window, renderer, audio and cursors, which pass between the shell
/// (`Shell`'s menus) and a game (`App`); the shell stays loaded during a game.
struct Host<'a> {
    vfs: &'a rgenerals_assets::vfs::VirtualFileSystem,
    export: PathBuf,
    paused: bool,
    shell: Option<shell::Shell>,
    app: Option<Box<App<'a>>>,
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    audio: Option<audio::Audio<'a>>,
    cursors: Option<cursor::Bank>,
    controls: scene::Controls,
    display: display::Display,
    last: Instant,
    next_redraw: Instant,
    error: Option<String>,
    /// The shell map's game drawn behind the menus.
    backdrop: Option<Box<App<'a>>>,
    backdrop_tried: bool,
    /// The shell map's world is on the loader thread.
    backdrop_loading: bool,
    starting: Option<Starting>,
    /// A LAN game's seat, for the game the start is loading.
    network: Option<shell::NetworkStart>,
    /// None runs the loads on this thread (tests).
    loader: Option<Loader>,
}
impl<'a> Host<'a> {
    fn new_audio(&self, catalog: &rgenerals_assets::data::Catalog) -> audio::Audio<'a> {
        let mut audio = audio::Audio::new(self.vfs, audio::Bank::load(catalog), true);
        match std::fs::read("artifacts/audio-options.json") {
            Ok(bytes) => match serde_json::from_slice::<[f32; 3]>(&bytes) {
                Ok(values) => audio.set_preferences(values),
                Err(error) => crate::report!("Audio options: {error}"),
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => crate::report!("Audio options: {error}"),
        }
        audio
    }
    fn open_shell(&mut self) -> Result<(), Box<dyn Error>> {
        if self.shell.is_none() {
            let mut shell = shell::Shell::load(self.vfs, PathBuf::from("artifacts"))?;
            if self.audio.is_none() {
                let catalog = rgenerals_assets::data::Catalog::load(self.vfs)?;
                self.audio = Some(self.new_audio(&catalog));
            }
            if self.cursors.is_none() {
                self.cursors = Some(cursor::Bank::load(&shell.bar, self.vfs)?);
            }
            if let Some(audio) = &self.audio {
                shell.option_defaults = audio.bank.settings.defaults;
            }
            self.shell = Some(shell);
        }
        if let Some(mut renderer) = self.renderer.take() {
            self.upload_shell(&mut renderer);
            self.renderer = Some(renderer);
        }
        Ok(())
    }
    /// The renderer's world (the shell map's, else none) and the shell's window art.
    fn upload_shell(&mut self, renderer: &mut Renderer) {
        match &mut self.backdrop {
            Some(app) => {
                renderer.set_terrain(&app.terrain);
                app.terrain.camera.screen = renderer.size();
            }
            None => renderer.clear_terrain(),
        }
        if let Some(shell) = &mut self.shell {
            renderer.set_art(&shell.art);
            shell.art_dirty = false;
        }
    }
    /// Shell::showShellMap once the shell shows: the shell map's game starts (once per
    /// visit) and its world goes to the renderer.
    fn show_shell_map(&mut self) {
        if self.backdrop.is_some() || self.backdrop_tried {
            return;
        }
        self.backdrop_tried = true;
        self.backdrop_loading = true;
        let presets =
            (self.shell.as_ref()).map_or_else(Default::default, |s| display::Presets::load(&s.bar));
        self.submit(Job::ShellMap(self.display.settings(&presets)));
    }
    /// A load on the loader thread, or at once without one.
    fn submit(&mut self, job: Job) {
        let job = match &self.loader {
            Some(loader) => match loader.jobs.send(job) {
                Ok(()) => return,
                Err(mpsc::SendError(job)) => job,
            },
            None => job,
        };
        let loaded = load(self.vfs, job, &|_| {});
        self.receive(loaded);
    }
    /// The loader thread's finished loads.
    fn poll_loader(&mut self) {
        while let Some(loaded) = (self.loader.as_ref()).and_then(|l| l.loaded.try_recv().ok()) {
            self.receive(loaded);
        }
    }
    fn receive(&mut self, loaded: Loaded) {
        match loaded {
            Loaded::ShellMap(result) => {
                // A game started meanwhile ends the shell map.
                if !std::mem::take(&mut self.backdrop_loading) {
                    return;
                }
                match result.and_then(|built| {
                    built
                        .map(|(name, source, built)| self.backdrop_app(name, source, built))
                        .transpose()
                        .map_err(|error| error.to_string())
                }) {
                    Ok(app) => self.backdrop = app.map(Box::new),
                    Err(error) => crate::report!("Shell map: {error}"),
                }
                if let Some(mut renderer) = self.renderer.take() {
                    self.upload_shell(&mut renderer);
                    self.renderer = Some(renderer);
                }
                self.last = Instant::now();
            }
            Loaded::Progress(step) => {
                if self.starting.is_some()
                    && let Some(shell) = &mut self.shell
                {
                    shell.load_progress(step);
                }
            }
            Loaded::Game(result) => {
                let Some(starting) = self.starting.take() else {
                    return;
                };
                let (failed, path) = (starting.failed, starting.path.clone());
                if let Err(error) =
                    (result.map_err(Into::into)).and_then(|built| self.finish_game(starting, built))
                {
                    self.game_failed(failed, &path, &error.to_string());
                }
                self.last = Instant::now();
            }
        }
    }
    /// Shell::showShellMap: GameData `ShellMapName` as a GAME_SHELL game with the map's
    /// own sides, teams and scripts, the camera at its InitialCameraPosition.
    fn backdrop_app(
        &mut self,
        name: String,
        source: serde_json::Value,
        built: Built,
    ) -> Result<App<'a>, Box<dyn Error>> {
        let mut app = self.new_app(source, name, Recorder::None, true, built)?;
        initial_camera(&app.player, &mut app.terrain);
        Ok(app)
    }
    /// GameLogic::startNewGame of a scenario at the lobby's FPS limit, a loaded save
    /// or a replay's playback, on this thread (the original's `-file`).
    fn start_game(&mut self, start: Start, fps: u32) -> Result<(), Box<dyn Error>> {
        let starting = self.prepare_game(start, fps, None, Failed::Start)?;
        let built = present_value(self.vfs, starting.source.clone(), &starting.name, &|_| {})?;
        self.finish_game(starting, built)
    }
    /// The same start with its world built on the loader thread while the load
    /// screen draws.
    fn begin_game(
        &mut self,
        start: Start,
        fps: u32,
        campaign: Option<campaign::State>,
        failed: Failed,
    ) {
        let path = match &start {
            Start::Scenario(p) | Start::Save(p) | Start::Replay(p) => p.clone(),
        };
        match self.prepare_game(start, fps, campaign, failed) {
            Ok(starting) => {
                let job = Job::Game(starting.source.clone(), starting.name.clone());
                self.starting = Some(starting);
                self.submit(job);
            }
            Err(error) => self.game_failed(failed, &path, &error.to_string()),
        }
    }
    /// A start that failed returns to the lobby with the error, or a load to the main
    /// menu with GUI:ErrorLoadingGame.
    fn game_failed(&mut self, failed: Failed, path: &std::path::Path, error: &str) {
        let Some(shell) = &mut self.shell else {
            return;
        };
        match failed {
            Failed::Start => {
                crate::report!("Starting the skirmish: {error}");
                shell.requests.clear();
                shell.start_failed(error);
            }
            Failed::Load => {
                crate::report!("Loading {}: {error}", path.display());
                shell.forget_launch();
                shell.load_failed(&path.display().to_string());
            }
        }
    }
    /// The start's scenario read and the shell map ended before its world loads.
    fn prepare_game(
        &mut self,
        start: Start,
        fps: u32,
        campaign: Option<campaign::State>,
        failed: Failed,
    ) -> Result<Starting, Box<dyn Error>> {
        let (source, path, saved, recorder) = match start {
            Start::Scenario(path) => {
                let mut source: serde_json::Value = serde_json::from_slice(&std::fs::read(&path)?)?;
                // A single player game's props follow the display settings, as the
                // shell map's do.
                if source.get("map_sides") == Some(&serde_json::Value::Bool(true))
                    && source.get("map_props").is_none()
                {
                    let presets = (self.shell.as_ref())
                        .map_or_else(Default::default, |s| display::Presets::load(&s.bar));
                    let d = self.display.settings(&presets);
                    source["map_props"] = serde_json::to_value(
                        rgenerals_scenario::map_objects::MapProps::single_player(
                            d.trees,
                            d.level,
                            d.shadow_volumes,
                        ),
                    )?;
                }
                let header = replay_header(&source);
                (source, path, None, Recorder::Record(header))
            }
            Start::Save(path) => {
                let (source, world) = persist::read_save(&path)?;
                (source, path, Some(world), Recorder::None)
            }
            Start::Replay(path) => {
                let (_, mut source) = persist::read_replay(&path)?;
                source["replay"] = serde_json::Value::Bool(true);
                (source, path.clone(), None, Recorder::Playback(path))
            }
        };
        // Shell::hideShellMap: the shell map's game ends (MSG_CLEAR_GAME_DATA), and
        // its sounds with it.
        if self.backdrop.take().is_some()
            && let Some(audio) = &mut self.audio
        {
            audio.reset();
        }
        self.backdrop_tried = false;
        self.backdrop_loading = false;
        self.load_progress(LOAD_PROGRESS_START);
        Ok(Starting {
            name: path.display().to_string(),
            source,
            path,
            saved,
            recorder,
            fps,
            campaign,
            failed,
        })
    }
    /// The rest of startNewGame once the world has loaded.
    fn finish_game(&mut self, starting: Starting, built: Built) -> Result<(), Box<dyn Error>> {
        let Starting {
            source,
            name,
            path,
            saved,
            recorder,
            fps,
            campaign,
            ..
        } = starting;
        let mut app = self.new_app(source, name.clone(), recorder, false, built)?;
        self.load_progress(LOAD_PROGRESS_MAX_ALL_THE_FREAKN_OBJECTS);
        if let Some(world) = saved {
            if let Err(error) = app.player.load(&world) {
                let error = format!("Loading save {name} failed: {error}");
                self.return_devices(app, &error);
                return Err(error.into());
            }
            if let Some(view) = persist::read_save_info(&path).ok().and_then(|i| i.view) {
                app.terrain.camera.restore_view(view);
            }
            let client = persist::read_save_client(&path).unwrap_or_default();
            if let Ok(ghosts) = serde_json::from_value(client["ghosts"].clone()) {
                app.terrain.ghosts = app.terrain.loaded_ghosts(ghosts);
            }
            if let Ok(trees) = serde_json::from_value(client["trees"].clone()) {
                app.player.forest.load_trees(trees);
            }
            if let Some(particles) = &mut app.player.particles {
                particles.load(&client["particles"]);
            }
            app.triggers.loaded = true;
            if let Ok(saved) = serde_json::from_value::<Vec<(String, Vec<(u32, f32)>)>>(
                client["animations"].clone(),
            ) {
                // The same setup binds the same units in the same order.
                for ((unit, binding), (saved_unit, fractions)) in
                    app.player.model_states.iter_mut().zip(saved)
                {
                    if *unit == saved_unit {
                        binding.restore_fractions(&fractions.into_iter().collect());
                    }
                }
            }
            app.skip_script_history();
            if let Ok(radar) = serde_json::from_value(client["radar"].clone()) {
                app.triggers.radar = radar;
            }
            if let Ok(tints) = serde_json::from_value(client["tints"].clone()) {
                app.player.tints = tints;
            }
            if let Ok(stealth) = serde_json::from_value(client["stealth"].clone()) {
                app.player.stealth = stealth;
            }
            app.player.sway.load(&client["sway"]);
            if let Ok(academy) = serde_json::from_value(client["academy"].clone()) {
                app.player.academy = academy;
            }
            if let Ok((live, hidden)) = serde_json::from_value(client["beacons"].clone()) {
                (app.player.beacons.live, app.player.beacons.hidden) = (live, hidden);
            }
            // `latest_session_traces_marks` restores the same save from the session's
            // own copy, which a later save under the same name cannot overwrite.
            let copy = self.export.with_file_name("loaded.sav");
            if let Err(error) = std::fs::copy(&path, &copy) {
                crate::report!("Copying {} to {}: {error}", path.display(), copy.display());
            }
            app.log.line(&app.player, &format!("Loaded save {name}"));
        }
        self.load_progress(LOAD_PROGRESS_POST_INITIAL_NETWORK_BUILDINGS);
        app.player.paused = self.paused;
        app.player.fps = fps;
        if let Some(start) = self.network.take() {
            // A map transfer's network carries on into the game.
            let transferred = self.shell.as_mut().and_then(|s| s.transferred.take());
            app.player.network = Some(match transferred {
                Some(mut network) => {
                    network.restart_clock();
                    network
                }
                None => match playback::Network::new(&start) {
                    Ok(network) => network,
                    Err(error) => {
                        let error = format!("Starting the network game failed: {error}");
                        self.return_devices(app, &error);
                        return Err(error.into());
                    }
                },
            });
        }
        app.campaign = campaign;
        // startNewGame ends with ShowControlBar(FALSE).
        app.show_control_bar();
        app.save_session();
        self.load_progress(LOAD_PROGRESS_END);
        if let (Some(window), Some(renderer)) = (self.window.take(), self.renderer.take()) {
            // The shell's window already holds the cursor (Start was clicked in it), so
            // no CursorEntered arrives for the game's edge scrolling.
            if let Some(shell) = &self.shell {
                app.cursor_inside = true;
                app.cursor = shell.cursor;
            }
            app.attach(window, renderer);
        }
        self.app = Some(Box::new(app));
        Ok(())
    }
    /// GameLogic::updateLoadProgress: the load screen's bar at a load step, drawn at
    /// once (LoadScreen::update redraws the windows mid-load).
    fn load_progress(&mut self, progress: i32) {
        let (Some(shell), Some(renderer)) = (&mut self.shell, &mut self.renderer) else {
            return;
        };
        if !shell.loading() {
            return;
        }
        shell.load_progress(progress);
        text::begin_frame();
        let canvas = shell.draw();
        if let Err(error) = renderer.draw(&canvas, None) {
            crate::report!("Load screen: {error}");
        }
    }
    /// A game's App over its loaded scenario, without devices; `backdrop` is the shell map's
    /// game behind the menus (Shell::showShellMap), with no HUD, input or sound.
    fn new_app(
        &mut self,
        source: serde_json::Value,
        name: String,
        recorder: Recorder,
        backdrop: bool,
        (mut player, terrain, catalog): Built,
    ) -> Result<App<'a>, Box<dyn Error>> {
        let vfs = self.vfs;
        // A replay sends nothing of its own.
        if !backdrop && !matches!(recorder, Recorder::Playback(_)) {
            player.retaliation = Some(self.controls.retaliation);
        }
        player.observer.follow = !backdrop && matches!(recorder, Recorder::Playback(_));
        if player.observer.follow {
            // startNewGame: a replay tells how to fast-forward.
            let line = ingame::text(&player.control_bar, "GUI:FastForwardInstructions").to_owned();
            let frame = player.world.tick();
            player
                .in_game
                .add_message_text(&player.control_bar, line, frame);
        }
        // The shell map's game is silent; the shell keeps its devices while it runs.
        let audio = if backdrop {
            audio::Audio::new(vfs, audio::Bank::load(&catalog), false)
        } else if let Some(audio) = self.audio.take() {
            audio
        } else {
            self.new_audio(&catalog)
        };
        let mut triggers = sounds::Triggers::load(&catalog, &player.templates);
        triggers.map_ambient = player.map_ambient.clone();
        let cursors = if backdrop {
            Default::default()
        } else if let Some(cursors) = self.cursors.take() {
            cursors
        } else {
            cursor::Bank::load(&player.control_bar, vfs)?
        };
        let app = App {
            player,
            audio,
            triggers,
            terrain,
            cursors,
            name,
            dragging: [false; 3],
            look_at: look_at::LookAt::default(),
            mode: input::Mode::Normal,
            input_was_disabled: false,
            cursor_hidden: false,
            generals: false,
            options: None,
            controls: self.controls,
            display: self.display,
            display_settings: Default::default(),
            quit: false,
            diplomacy: false,
            net: Default::default(),
            solo: Default::default(),
            solo_rows: 0,
            exit: false,
            transitions: transition::Handler::parse(&String::from_utf8_lossy(
                &vfs.read("data/ini/windowtransitions.ini")
                    .unwrap_or_default(),
            )),
            windows: Default::default(),
            transition_credit: 0.0,
            quit_closing: false,
            confirm: None,
            speech: 0,
            script_sounds: 0,
            script_sounds_at: 0,
            script_sounds_named: 0,
            sound_suspends: 0,
            audio_removals: 0,
            audio_paused: None,
            script_camera: script_camera::State::default(),
            movie_library: None,
            screen_movie: None,
            radar_movie: None,
            volume_overrides: 0,
            volume_drag: None,
            last_group: None,
            views: [None; 8],
            replay_camera: None,
            last_click: None,
            last_right: None,
            cursor_inside: false,
            focused: false,
            window: None,
            renderer: None,
            last: Instant::now(),
            next_redraw: Instant::now(),
            cursor: [0.0; 2],
            still_since: Instant::now(),
            pressed: [[0.0; 2]; 3],
            right_down: (Instant::now(), [0.0; 2]),
            drag_selecting: false,
            force_attack: false,
            waypoint_mode: false,
            prefer_selection: false,
            shift: false,
            ctrl: false,
            alt: false,
            tracking: false,
            guard_hint: None,
            source,
            recorder,
            campaign: None,
            save_load: None,
            ui_frame: 0,
            next: None,
            log: if backdrop {
                Default::default()
            } else {
                log::keep_previous(&self.export);
                log::Log::create(&self.export.with_file_name("game.log"))
            },
            perf: if backdrop {
                perf::Perf::none()
            } else {
                perf::Perf::create(&self.export.with_file_name("perf.log"))
            },
            laps: Default::default(),
            event_start: None,
            wait_start: None,
            export: self.export.clone(),
            saved: 0,
            error: None,
            backdrop,
            overlay: None,
        };
        let mut app = app;
        app.display_settings = app
            .display
            .settings(&display::Presets::load(&app.player.control_bar));
        Ok(app)
    }
    /// The game is over: its devices go back to the host, and the score screen
    /// (ScoreScreen.wnd) shows its results before the main menu.
    fn end_game(&mut self) -> Result<(), Box<dyn Error>> {
        let Some(app) = self.app.take() else {
            return Ok(());
        };
        // The shell shows the cursor a disabled game's input hid.
        for window in [&app.window, &self.window].into_iter().flatten() {
            window.set_cursor_visible(true);
        }
        self.open_shell()?;
        let shell = self.shell.as_mut().unwrap();
        let mut result = shell::game_result(&app.player, &shell.factions);
        // ScoreScreenInit's canSaveReplay and isInReplayGame.
        result.recorded = matches!(app.recorder, Recorder::Record(_));
        result.replay = matches!(app.recorder, Recorder::Playback(_));
        // populatePlayerInfo: the local row's War School advice in a skirmish, not a
        // replay.
        if !result.replay {
            let mut seed = app.player.world.tick();
            result.advice = shell::war_school_advice(
                &app.player,
                app.controls.alternate_mouse,
                &mut |lo, hi| {
                    seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    lo + ((seed >> 8) as i64 % i64::from((hi - lo + 1).max(1))) as i32
                },
            );
        }
        self.take_devices(app);
        self.open_shell()?;
        if let Some(shell) = &mut self.shell {
            shell.show_score(result);
        }
        self.last = Instant::now();
        Ok(())
    }
    /// The game's own next game: a save loaded from its menu shows the shell's load
    /// screen first (ShellGameLoadScreen), which then asks for the save; restarts
    /// replace the game at once.
    fn next_game(&mut self, start: Start) -> Result<(), Box<dyn Error>> {
        let Start::Save(path) = start else {
            return self.switch_game(start);
        };
        if let Some(app) = self.app.take() {
            for window in [&app.window, &self.window].into_iter().flatten() {
                window.set_cursor_visible(true);
            }
            self.take_devices(app);
        }
        self.open_shell()?;
        if let Some(shell) = &mut self.shell {
            shell.load_from_game(path);
        }
        self.last = Instant::now();
        Ok(())
    }
    /// A save or replay replaces the game (doLoadGame, playbackFile); one that fails
    /// to load leaves the shell's main menu with the error.
    fn switch_game(&mut self, start: Start) -> Result<(), Box<dyn Error>> {
        if let Some(app) = self.app.take() {
            self.take_devices(app);
        }
        self.open_shell()?;
        if let Some(shell) = &mut self.shell {
            shell.forget_launch();
        }
        // CampaignManager::xfer's load; a mission save (GameState::loadGame) then
        // starts its mission's map anew, as MSG_NEW_GAME at the saved difficulty and
        // rank points.
        let info = match &start {
            Start::Save(p) => persist::read_save_info(p).ok(),
            _ => None,
        };
        if let Some(info) = &info
            && let Some(state) = &info.campaign
            && let Some(shell) = &mut self.shell
        {
            shell.resume_campaign(state, !info.mission_map.is_empty());
            if !info.mission_map.is_empty() {
                self.last = Instant::now();
                return Ok(());
            }
        }
        self.begin_game(start, 30, info.and_then(|i| i.campaign), Failed::Load);
        self.last = Instant::now();
        Ok(())
    }
    /// A game that failed to start before it took the window logs why in its debug
    /// log, then gives the shell back its audio and cursors (else the lobby goes
    /// silent and the cursors blank).
    fn return_devices(&mut self, mut app: App<'a>, error: &str) {
        app.log.line(&app.player, error);
        let App {
            mut audio, cursors, ..
        } = app;
        audio.reset();
        self.audio = Some(audio);
        self.cursors = Some(cursors);
    }
    /// The game's last session write, then its window, renderer, audio and cursors go
    /// back to the host.
    fn take_devices(&mut self, mut app: Box<App<'a>>) {
        app.save_session();
        let App {
            mut audio,
            cursors,
            window,
            renderer,
            controls,
            display,
            ..
        } = *app;
        audio.reset();
        self.audio = Some(audio);
        self.cursors = Some(cursors);
        self.controls = controls;
        self.display = display;
        self.window = window;
        self.renderer = renderer;
        if let Some(window) = &self.window {
            window.set_title("rgenerals");
        }
    }
    fn fail(&mut self, event_loop: &ActiveEventLoop, error: impl ToString) {
        self.error = Some(error.to_string());
        event_loop.exit();
    }
    /// The shell's requests to the host.
    fn shell_requests(&mut self, event_loop: &ActiveEventLoop) {
        let Some(shell) = &mut self.shell else {
            return;
        };
        for request in std::mem::take(&mut shell.requests) {
            match request {
                shell::Request::Load(path) => {
                    if let Err(error) = self.switch_game(Start::Save(path)) {
                        self.fail(event_loop, error);
                    }
                    return;
                }
                shell::Request::Replay(path) => {
                    if let Err(error) = self.switch_game(Start::Replay(path)) {
                        self.fail(event_loop, error);
                    }
                    return;
                }
                shell::Request::Start {
                    scenario,
                    fps,
                    network,
                } => {
                    self.network = network;
                    let campaign = self.shell.as_ref().and_then(|s| s.campaign_state());
                    self.begin_game(Start::Scenario(scenario), fps, campaign, Failed::Start);
                    return;
                }
                shell::Request::Quit => event_loop.exit(),
                shell::Request::Sound(name) => {
                    if let Some(audio) = &mut self.audio {
                        audio.add_to(&mut audio::Event::new(&name), None);
                    }
                }
                shell::Request::Music(name) => {
                    if let Some(audio) = &mut self.audio {
                        audio.add_to(&mut audio::Event::new(&name), None);
                    }
                }
                shell::Request::StopSound(name) => {
                    if let Some(audio) = &mut self.audio {
                        audio.remove_matching(Some(&name));
                    }
                }
                shell::Request::StopMovieAudio => {
                    if let Some(audio) = &mut self.audio {
                        audio.stop_movie();
                    }
                }
                shell::Request::Silence => {
                    if let Some(audio) = &mut self.audio {
                        audio.reset();
                    }
                }
                shell::Request::Options => {
                    if let (Some(audio), Some(shell)) = (&self.audio, &mut self.shell) {
                        let presets = display::Presets::load(&shell.bar);
                        let size = self
                            .renderer
                            .as_ref()
                            .map_or([800, 600], |r| r.size().map(|v| v as u32));
                        shell.options = Some(
                            scene::Options::new(
                                audio.preferences(),
                                self.controls,
                                self.display,
                                &presets,
                                false,
                                size,
                            )
                            .with_lan_ips(
                                rgenerals_scenario::lan::local_ips(),
                                &shell.saved_lan_ip(),
                            ),
                        );
                    }
                }
                shell::Request::ApplyOptions(values) => {
                    if let Some(audio) = &mut self.audio {
                        audio.set_preferences(values.volumes);
                    }
                    if let Err(error) = save_audio_preferences(values.volumes) {
                        crate::report!("Audio options: {error}");
                    }
                    self.controls = values.controls;
                    if let Err(error) = save_controls(values.controls) {
                        crate::report!("Mouse options: {error}");
                    }
                    self.display = values.accepted_display();
                    if let Err(error) = save_display(&self.display) {
                        crate::report!("Display options: {error}");
                    }
                }
            }
        }
    }
    /// One shell frame: its 30 Hz updates, the map preview, the window draw and the
    /// interface sounds.
    fn shell_frame(&mut self, event_loop: &ActiveEventLoop) {
        self.poll_loader();
        if self.app.is_some() {
            return;
        }
        if self.renderer.is_some() && self.shell.as_ref().is_some_and(|s| s.wants_shell_map()) {
            self.show_shell_map();
        }
        let now = Instant::now();
        let elapsed = now.duration_since(self.last).as_secs_f32();
        self.last = now;
        let Some(shell) = &mut self.shell else {
            return;
        };
        shell.shell_map = self.backdrop.is_some();
        shell.shell_map_loading = self.backdrop_loading;
        shell.advance(elapsed);
        shell.load_preview(self.vfs);
        shell.load_movies(self.vfs);
        if let (Some(pcm), Some(audio)) = (shell.movie_audio.take(), &mut self.audio) {
            audio.play_movie(pcm);
        }
        if let Some(renderer) = &mut self.renderer
            && shell.art_dirty
        {
            renderer.set_art(&shell.art);
            shell.art_dirty = false;
        }
        text::begin_frame();
        let canvas = shell.draw();
        if let (Some(window), Some(cursors)) = (&self.window, &mut self.cursors) {
            cursors.set(window, "Arrow");
        }
        // With the shell map running, its frame updates the one audio manager.
        if let Some(audio) = &mut self.audio
            && self.backdrop.is_none()
        {
            let listener = audio::Listener {
                ground: [0.0; 3],
                camera: [0.0; 3],
                local: None,
                view: None,
            };
            audio.update_with(None, &listener);
        }
        // The shell map's frame draws the world with the shell's windows over it.
        if let (Some(app), Some(window)) = (&mut self.backdrop, &self.window) {
            // The shell map's game plays its sounds, music and speech through the
            // shell's audio (the one AudioManager), heard from its camera.
            let id = window.id();
            app.window = self.window.take();
            app.renderer = self.renderer.take();
            app.overlay = Some(canvas);
            if let Some(audio) = &mut self.audio {
                std::mem::swap(audio, &mut app.audio);
            }
            app.window_event(event_loop, id, WindowEvent::RedrawRequested);
            if let Some(audio) = &mut self.audio {
                std::mem::swap(audio, &mut app.audio);
            }
            self.window = app.window.take();
            self.renderer = app.renderer.take();
            if let Some(error) = app.error.take() {
                self.fail(event_loop, error);
            }
        } else if let Some(renderer) = &mut self.renderer {
            let drawn = renderer.draw(&canvas, None);
            save_capture(renderer);
            match drawn {
                Ok(true) => {
                    if let Some(window) = &self.window {
                        window.request_redraw();
                    }
                }
                Ok(false) => {}
                Err(error) => self.fail(event_loop, error),
            }
        }
        // Shell::hideShellMap (the credits): the shell map's game and its sounds end
        // before the screen's own music starts; showing the shell map again starts a
        // new one.
        if self.shell.as_ref().is_some_and(|s| !s.shows_shell_map())
            && self.backdrop.take().is_some()
        {
            if let Some(audio) = &mut self.audio {
                audio.reset();
            }
            self.backdrop_tried = false;
            if let Some(mut renderer) = self.renderer.take() {
                self.upload_shell(&mut renderer);
                self.renderer = Some(renderer);
            }
        }
        self.shell_requests(event_loop);
    }
}
impl ApplicationHandler for Host<'_> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() || self.app.as_ref().is_some_and(|a| a.window.is_some()) {
            return;
        }
        let result = (|| -> Result<_, Box<dyn Error>> {
            let window = Arc::new(
                event_loop.create_window(
                    Window::default_attributes()
                        .with_title("rgenerals")
                        .with_inner_size(PhysicalSize::new(1920, 1200))
                        .with_min_inner_size(LogicalSize::new(640.0, 480.0)),
                )?,
            );
            let renderer = pollster::block_on(Renderer::new(window.clone()))?;
            Ok((window, renderer))
        })();
        match result {
            Ok((window, mut renderer)) => {
                crate::report!("Game client adapter: {}", renderer.adapter);
                let cursors = match (&mut self.app, &mut self.cursors) {
                    (Some(app), _) => &mut app.cursors,
                    (None, Some(cursors)) => cursors,
                    (None, None) => return,
                };
                cursors.install(event_loop);
                cursors.set(&window, "Arrow");
                if let Some(app) = &mut self.app {
                    app.attach(window, renderer);
                } else {
                    self.upload_shell(&mut renderer);
                    let _ = window.set_cursor_grab(CursorGrabMode::Confined);
                    self.window = Some(window);
                    self.renderer = Some(renderer);
                }
                self.last = Instant::now();
            }
            Err(error) => self.fail(event_loop, error),
        }
    }
    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        if matches!(event, WindowEvent::CloseRequested) {
            event_loop.exit();
            return;
        }
        if let Some(app) = &mut self.app {
            app.window_event(event_loop, id, event);
            if let Some(error) = app.error.take() {
                self.error = Some(error);
                return;
            }
            if let Some(start) = app.next.take() {
                if let Err(error) = self.next_game(start) {
                    self.fail(event_loop, error);
                }
            } else if app.exit
                && let Err(error) = self.end_game()
            {
                self.fail(event_loop, error);
            }
            return;
        }
        let Some(shell) = &mut self.shell else {
            return;
        };
        match event {
            WindowEvent::Resized(size) => {
                if let Some(renderer) = &mut self.renderer {
                    renderer.resize(size.width, size.height);
                    if let Some(app) = &mut self.backdrop {
                        app.terrain.camera.screen = renderer.size();
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                if let Some(renderer) = &self.renderer {
                    shell.mouse_move(renderer.logical_position(position.x, position.y));
                }
            }
            WindowEvent::Focused(focused) => {
                if let Some(window) = &self.window {
                    let mode = if focused {
                        CursorGrabMode::Confined
                    } else {
                        CursorGrabMode::None
                    };
                    let _ = window.set_cursor_grab(mode);
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let lines = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 80.0,
                };
                shell.wheel(lines);
            }
            WindowEvent::MouseInput { state, button, .. } => match (state, button) {
                (ElementState::Pressed, MouseButton::Left) => shell.press(false),
                (ElementState::Pressed, MouseButton::Right) => shell.press(true),
                (ElementState::Released, MouseButton::Left) => shell.release(),
                _ => {}
            },
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state == ElementState::Pressed {
                    let code = event.physical_key;
                    if code == PhysicalKey::Code(KeyCode::F12)
                        && let Some(renderer) = &mut self.renderer
                    {
                        renderer.capture = true;
                    }
                    shell.key(
                        code == PhysicalKey::Code(KeyCode::Escape),
                        matches!(
                            code,
                            PhysicalKey::Code(KeyCode::Enter | KeyCode::NumpadEnter)
                        ),
                        code == PhysicalKey::Code(KeyCode::Backspace),
                        event.text.as_deref(),
                    );
                }
            }
            WindowEvent::RedrawRequested => self.shell_frame(event_loop),
            _ => {}
        }
        self.shell_requests(event_loop);
    }
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(app) = &mut self.app {
            app.about_to_wait(event_loop);
            if let Some(start) = app.next.take() {
                if let Err(error) = self.next_game(start) {
                    self.fail(event_loop, error);
                }
            } else if app.exit
                && let Err(error) = self.end_game()
            {
                self.fail(event_loop, error);
            }
            return;
        }
        let now = Instant::now();
        if now >= self.next_redraw {
            if let Some(window) = &self.window
                && window.inner_size().width > 0
                && window.inner_size().height > 0
            {
                window.request_redraw();
            }
            self.next_redraw = now + Duration::from_millis(16);
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(self.next_redraw));
    }
    fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {
        if let Some(app) = &mut self.app {
            app.new_events(event_loop, cause);
        }
    }
}

#[cfg(test)]
mod animated_tests {
    use rgenerals_sim::objects::{DrawData, ThingTemplate};
    #[test]
    fn every_template_sharing_the_ranger_draw_animates_presented_first() {
        let draw = |model: &str, animation: Option<&str>| DrawData {
            model: model.into(),
            primary_animation: animation.map(Into::into),
            primary_mode: Some("LOOP".into()),
            primary_firing_only: false,
            primary_finish_between: false,
            moving_animation: None,
            dying_animation: None,
            turret: None,
            idle_animation: None,
            damaged_model: None,
            rubble_model: None,
            ..Default::default()
        };
        let template = |name: &str, d: Option<DrawData>| ThingTemplate {
            name: name.into(),
            draw: d,
            ..Default::default()
        };
        let ranger = draw("AIRngr_SKN", Some("AIRngr_SKL.AIRngr_ATA"));
        let templates = [
            template("AmericaCommandCenter", Some(draw("ABBarracks", None))),
            template("AmericaInfantryRanger", Some(ranger.clone())),
            template("AmericaVehicleDozer", Some(draw("AVDozer", None))),
            template("RangerCopy", Some(ranger)),
            template("StaticRanger", Some(draw("AIRngr_SKN", None))),
        ];
        // No Ranger at load (a skirmish start): the produced ones still animate.
        assert_eq!(super::animated_templates(&templates, &[0, 2]), [1, 3]);
        assert_eq!(super::animated_templates(&templates, &[3, 0]), [3, 1]);
        assert!(super::animated_templates(&templates[..1], &[0]).is_empty());
    }
}

#[cfg(test)]
mod shader_tests {
    #[test]
    fn shaders_parse_and_validate_without_a_device() {
        for source in [
            include_str!("terrain.wgsl"),
            include_str!("shader.wgsl"),
            include_str!("particle.wgsl"),
        ] {
            let module = naga::front::wgsl::parse_str(source).unwrap();
            naga::valid::Validator::new(
                naga::valid::ValidationFlags::all(),
                naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap();
        }
    }
}

#[cfg(test)]
mod installed_shadow_poses {
    /// Local integration: a stock Comanche drawn by its animated static model casts
    /// the shadow of its current pose: the geometry the volume pass uses for it moves
    /// its rotor from tick to tick.
    #[test]
    fn comanche_shadow_follows_its_rotor_animation() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 30,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [{"id": 1, "player": 1, "unit": "AmericaVehicleComanche",
                "position": [800.0, 600.0, 40.0], "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}}],
            "messages": [],
            "construction": {"players": [{"player": 1, "money": 0}], "shroud_disabled": true}
        })).unwrap();
        let map = rgenerals_assets::map::load(vfs, "maps/tournament desert/tournament desert.map")
            .unwrap();
        let mut view = crate::terrain::View::new(map, None);
        let mut player = crate::playback::Playback::new(prepared, false);
        let model = rgenerals_assets::w3d::load(vfs, "art/w3d/avcomanche.w3d").unwrap();
        let plan = crate::model::prepare(&model);
        view.static_models.push(crate::terrain::StaticModel {
            unit: "AmericaVehicleComanche".into(),
            model,
            plan,
            anim: None,
        });
        super::attach_model_states(vfs, &mut player, &mut view);
        let catalog = rgenerals_assets::data::Catalog::load(vfs).unwrap();
        view.casters = crate::shadow::casters(&catalog, &player.templates, &mut |m| {
            rgenerals_assets::w3d::load(vfs, &format!("art/w3d/{m}.w3d")).ok()
        });
        view.slot_casters = crate::shadow::slot_casters(&view, &player.templates);
        assert!(view.slot_casters[0].is_some());
        let rotor = view.static_models[0]
            .model
            .meshes
            .iter()
            .position(|m| m.name.ends_with("PROPELLER01"))
            .unwrap();
        let mut rotors = vec![];
        for _ in 0..2 {
            for _ in 0..3 {
                player.single_step();
            }
            view.update_actor_poses(&player).unwrap();
            let o = player.world.core().object(1).unwrap();
            let (caster, pose) = view.actor_shadow_pose(&player, o).expect("posed shadow");
            assert!(caster.meshes.iter().any(|m| m.mesh == rotor));
            assert!(!pose.hidden[rotor]);
            rotors.push(pose.positions[rotor].to_vec());
        }
        assert_ne!(rotors[0], rotors[1], "the rotor's shadow turns");
    }
}

#[cfg(test)]
mod installed_team_preparation {
    /// Local integration: the displayed missile pips follow getRemainingAmmo
    /// through firing, an interrupted attack, an empty clip and reload completion.
    /// Source-derived/local integration: CommandMap.ini's selection keys. Ctrl+Right
    /// walks to newer mobile units and wraps; Ctrl+Up takes the dozer; Q selects every
    /// non-dozer unit and W only aircraft; E adds the selection's template; H looks at
    /// the Command Center.
    #[test]
    fn original_selection_keys() {
        use crate::input;
        use rgenerals_sim::objects::Message;
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let units = [
            "AmericaCommandCenter",
            "AmericaVehicleDozer",
            "AmericaInfantryRanger",
            "AmericaInfantryRanger",
            "AmericaVehicleComanche",
        ];
        let objects: Vec<_> = units
            .iter()
            .enumerate()
            .map(|(i, unit)| {
                serde_json::json!({
                    "id": i + 1, "player": 1, "unit": unit,
                    "position": [500.0 + i as f32 * 80.0, 600.0, 40.0], "module_tags": null,
                    "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
                })
            })
            .collect();
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 100,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": objects, "messages": [],
            "construction": {"players": [{"player": 1, "money": 0}], "shroud_disabled": true}
        })).unwrap();
        let map = rgenerals_assets::map::load(vfs, "maps/tournament desert/tournament desert.map")
            .unwrap();
        let view = crate::terrain::View::new(map, None);
        let mut player = crate::playback::Playback::new(prepared, false);
        player.single_step();
        let apply = |player: &mut crate::playback::Playback, message: Message| {
            input::send(player, message).unwrap();
            player.single_step();
        };
        let selected = |player: &crate::playback::Playback| input::selection(player);
        // Nothing selected: the oldest mobile unit, then newer ones, wrapping.
        for expected in [2, 3, 4, 5, 2] {
            let (message, _) = input::cycle_selection(&player, true, false).unwrap();
            apply(&mut player, message);
            assert_eq!(selected(&player), vec![expected]);
        }
        let (message, _) = input::cycle_selection(&player, false, false).unwrap();
        apply(&mut player, message);
        assert_eq!(selected(&player), vec![5]);
        let (message, _) = input::cycle_selection(&player, true, true).unwrap();
        apply(&mut player, message);
        assert_eq!(selected(&player), vec![2]);
        for message in input::select_all(&view, &player, false) {
            apply(&mut player, message);
        }
        let mut all = selected(&player);
        all.sort_unstable();
        assert_eq!(all, vec![3, 4, 5]);
        for message in input::select_all(&view, &player, true) {
            apply(&mut player, message);
        }
        assert_eq!(selected(&player), vec![5]);
        apply(
            &mut player,
            Message::CreateSelectedGroup {
                new_group: true,
                objects: vec![3],
            },
        );
        let message = input::select_matching(&view, &player).message().unwrap();
        apply(&mut player, message);
        let mut rangers = selected(&player);
        rangers.sort_unstable();
        assert_eq!(rangers, vec![3, 4]);
        assert_eq!(input::command_center_view(&player), Some([500.0, 600.0]));
    }
    /// Source-derived/local integration: Escape's QuitMenu.wnd and Tab's Diplomacy.wnd
    /// come from the installed layouts, and holding Alt (waypoint mode) draws a
    /// Ranger's queued waypoints from where it stands instead of rally points.
    #[test]
    fn quit_menu_diplomacy_and_waypoint_paths() {
        use crate::scene::Action;
        use crate::{input, terrain};
        use rgenerals_sim::objects::Message;
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 100,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [{"id": 1, "player": 1, "unit": "AmericaInfantryRanger",
                "position": [1010.0, 649.0, 40.0], "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}}],
            "messages": [],
            "construction": {"players": [{"player": 1, "money": 0}], "shroud_disabled": true}
        })).unwrap();
        let mut player = crate::playback::Playback::new(prepared, false);
        let center = |name: &str| {
            let w = player.control_bar.windows.iter().find(|w| w.name == name);
            let [x0, y0, x1, y1] = w.unwrap_or_else(|| panic!("{name}")).rect;
            [(x0 + x1) as f32 / 2.0, (y0 + y1) as f32 / 2.0]
        };
        for (name, action) in [
            ("QuitMenu.wnd:ButtonReturn", Action::Quit),
            ("QuitMenu.wnd:ButtonExit", Action::Exit),
            ("QuitMenu.wnd:ButtonRestart", Action::Restart),
            ("QuitMenu.wnd:ButtonOptions", Action::Options),
            ("QuitMenu.wnd:ButtonSaveLoad", Action::SaveLoad),
        ] {
            let hit = crate::scene::quit_hit_test(&player, center(name), crate::scene::QUIT, true);
            assert_eq!(hit, action);
        }
        // With the game's input disabled Save/Load and Options take no click.
        let hit =
            |name| crate::scene::quit_hit_test(&player, center(name), crate::scene::QUIT, false);
        assert_eq!(hit("QuitMenu.wnd:ButtonSaveLoad"), Action::Panel);
        assert_eq!(hit("QuitMenu.wnd:ButtonOptions"), Action::Panel);
        assert_eq!(
            crate::scene::diplomacy_hit_test(&player, center("Diplomacy.wnd:ButtonHide")),
            Some(Action::Diplomacy)
        );
        // QuitMenu's Exit asks with the logo QuitMessageBoxYesNo: Yes at Ok's place.
        let ask = crate::scene::MessageBox::new(
            &player.control_bar,
            true,
            "GUI:QuitPopupTitle",
            "GUI:QuitPopupMessage",
            true,
        );
        assert!(!ask.title.is_empty() && !ask.message.starts_with("GUI:"));
        assert_eq!(
            ask.hit(&player.control_bar, center("QuitMessageBox.wnd:ButtonOk")),
            Some(crate::scene::Answer::Yes)
        );
        assert_eq!(
            ask.hit(
                &player.control_bar,
                center("QuitMessageBox.wnd:ButtonCancel")
            ),
            Some(crate::scene::Answer::No)
        );
        // GameLOD.ini's presets: Low drops shadows and the particles to 500, High keeps
        // 3000 with volumetric shadows; the video panel's windows load.
        let presets = crate::display::Presets::load(&player.control_bar);
        let [low, medium, high] = presets.0;
        assert_eq!(
            [low.max_particles, medium.max_particles, high.max_particles],
            [500, 1500, 3000]
        );
        assert!(!low.shadow_volumes && !medium.shadow_volumes && high.shadow_volumes);
        assert!(!low.cloud_map && medium.cloud_map && !low.buildup_scaffolds);
        for name in [
            "ComboBoxDetail",
            "ComboBoxResolution",
            "ComboBoxAntiAliasing",
            "SliderGamma",
            "WinAdvancedDisplayOptions",
            "LowResSlider",
            "ParticleCapSlider",
            "CheckShowProps",
        ] {
            let name = format!("OptionsMenu.wnd:{name}");
            assert!(
                player.control_bar.windows.iter().any(|w| w.name == name),
                "{name}"
            );
        }
        // The script engine's end-game and popup windows load with the in-game
        // layouts.
        for prefix in [
            "Victorious.wnd:",
            "Defeat.wnd:",
            "LocalDefeat.wnd:",
            "ObserverQuit.wnd:",
            "InGamePopupMessage.wnd:",
        ] {
            let windows = &player.control_bar.windows;
            assert!(
                windows.iter().any(|w| w.name.starts_with(prefix)),
                "{prefix}"
            );
        }
        // The stock buttons take MainButton's "Generals" 15 (unscaled at 800 wide),
        // the rows LabelRegular's Arial 10, unnamed windows Language.ini's default.
        crate::text::set_screen([800, 600]);
        let font = |name: &str| {
            let w = player.control_bar.windows.iter().find(|w| w.name == name);
            let font = crate::scene::window_font(&player, w.unwrap());
            (font.name, font.size, font.bold)
        };
        assert_eq!(
            font("QuitMenu.wnd:ButtonOptions"),
            ("Generals".into(), 15, false)
        );
        assert_eq!(
            font("Diplomacy.wnd:StaticTextPlayer0"),
            ("Arial".into(), 10, false)
        );
        crate::text::set_screen([1600, 1200]);
        assert_eq!(font("QuitMenu.wnd:ButtonOptions").1, 25, "adjustFontSize");
        let options = player
            .control_bar
            .windows
            .iter()
            .find(|w| w.name == "QuitMenu.wnd:ButtonOptions")
            .unwrap();
        let images: Vec<_> = options.images().collect();
        for image in [
            "Buttons-Left",
            "Buttons-Middle",
            "Buttons-Right",
            "Buttons-HiLite-Left",
        ] {
            assert!(images.contains(&image), "{image}");
        }
        let parent = player
            .control_bar
            .windows
            .iter()
            .find(|w| w.name == "QuitMenu.wnd:QuitMenuParent")
            .unwrap();
        assert_eq!(parent.enabled[0].color, [2, 2, 2, 190]);
        assert_eq!(parent.enabled[0].border, [47, 55, 168, 255]);
        assert!(
            player.control_bar.windows[options.parent.unwrap()].name == parent.name,
            "parents index the merged layouts"
        );
        for message in [
            Message::CreateSelectedGroup {
                new_group: true,
                objects: vec![1],
            },
            Message::DoMoveTo {
                position: [1150.0, 662.0, 0.0],
            },
            Message::AddWaypoint {
                position: [1150.0, 795.0, 0.0],
            },
        ] {
            input::send(&mut player, message).unwrap();
            player.single_step();
        }
        player.single_step();
        assert_eq!(terrain::selection_path(&player, false, 1), None);
        let (points, nodes) = terrain::selection_path(&player, true, 1).unwrap();
        let here = player.world.core().object(1).unwrap().position;
        assert_eq!(points[0], here);
        assert_eq!(points.len(), nodes.len() + 1);
        let last = nodes.last().unwrap();
        assert!(
            (last[0] - 1150.0).abs() < 10.0 && (last[1] - 795.0).abs() < 10.0,
            "{nodes:?}"
        );
    }
    #[test]
    fn default_mouse_left_clicks_command_or_select() {
        use crate::input::{self, Pick};
        use rgenerals_sim::objects::Message;
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id: u32, player: u32, unit: &str, x: f32| {
            serde_json::json!({"id": id, "player": player, "unit": unit,
                "position": [x, 649.0, 40.0], "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}})
        };
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 100,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [object(1, 1, "AmericaInfantryRanger", 1010.0),
                object(2, 1, "AmericaVehicleHumvee", 1060.0),
                object(3, 1, "AmericaInfantryRanger", 1110.0),
                object(4, 2, "AmericaInfantryRanger", 1160.0)],
            "messages": [],
            "construction": {"players": [{"player": 1, "money": 0}, {"player": 2, "money": 0}],
                "shroud_disabled": true}
        }))
        .unwrap();
        let mut player = crate::playback::Playback::new(prepared, false);
        player.single_step();
        // contextCommandForNewSelection: nothing selected always selects.
        assert!(!input::click_commands(&player, 4, false));
        input::send(
            &mut player,
            Message::CreateSelectedGroup {
                new_group: true,
                objects: vec![1],
            },
        )
        .unwrap();
        player.single_step();
        // The Ranger enters its Humvee and attacks the enemy; Shift prefers selection.
        assert!(input::click_commands(&player, 2, false));
        assert!(!input::click_commands(&player, 2, true));
        assert!(input::click_commands(&player, 4, true));
        assert_eq!(
            input::click_message(&player, Some(Pick::Actor(2)), None),
            Some(Message::Enter { target: 2 })
        );
        // Another own Ranger has nothing to do, so it is selected, not moved onto.
        assert!(!input::click_commands(&player, 3, false));
        assert_eq!(
            input::click_message(&player, Some(Pick::Actor(3)), None),
            None
        );
        let ground = [1010.0, 700.0, 40.0];
        assert_eq!(
            input::click_message(&player, Some(Pick::Ground(ground)), None),
            Some(Message::DoMoveTo { position: ground })
        );
    }
    #[test]
    fn comanche_ammo_pips_follow_the_missile_clip() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 1400,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [
                {"id": 1, "player": 1, "unit": "AmericaVehicleComanche", "position": [600.0, 1000.0, 40.0], "module_tags": null,
                 "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}},
                {"id": 2, "player": 2, "unit": "AmericaWarFactory", "position": [850.0, 1000.0, 40.0], "module_tags": null,
                 "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}}
            ],
            "messages": [
                {"tick": 0, "player": 1, "message": {"type": "create_selected_group", "new_group": true, "objects": [1]}},
                {"tick": 90, "player": 1, "message": {"type": "do_attack_object", "target": 2}},
                {"tick": 120, "player": 1, "message": {"type": "do_move_to", "position": [600.0, 1100.0, 40.0]}},
                {"tick": 150, "player": 1, "message": {"type": "do_attack_object", "target": 2}}
            ],
            "construction": {"players": [{"player": 1, "money": 0}, {"player": 2, "money": 0}], "shroud_disabled": true}
        })).unwrap();
        let mut player = crate::playback::Playback::new(prepared, false);
        let (mut partial, mut empty, mut refilled) = (false, false, false);
        for _ in 0..1400 {
            player.single_step();
            let core = player.world.core();
            let (remaining, size) = core.weapon_clip(1, 1).unwrap();
            assert_eq!(core.ammo_pips(1), Some((size, remaining)));
            partial |= remaining > 0 && remaining < size;
            empty |= remaining == 0;
            refilled |= empty && remaining == size;
        }
        assert!(
            partial && empty && refilled,
            "missiles must fire and reload after retargeting"
        );
    }
    /// Local integration: the live command bar cycles idle dozers, exposes
    /// garrison occupants and enables MOAB when its prerequisite science is owned.
    #[test]
    fn idle_workers_garrison_inventory_and_moab_buttons() {
        use crate::input;
        use rgenerals_sim::{command::Availability, objects::Message};
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let units = [
            "AmericaVehicleDozer",
            "AmericaVehicleDozer",
            "AmericaStrategyCenter",
            "AmericaInfantryRanger",
            "AmericaInfantryMissileDefender",
            "CivilianBunker01",
        ];
        let objects: Vec<_> = units
            .iter()
            .enumerate()
            .map(|(i, unit)| {
                serde_json::json!({
                    "id": i + 1, "player": 1, "unit": unit,
                    "position": [600.0 + i as f32 * 80.0, 600.0, 40.0], "module_tags": null,
                    "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
                })
            })
            .collect();
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 1000,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": objects, "messages": [],
            "construction": {"players": [{"player": 1, "money": 10000}], "shroud_disabled": true}
        })).unwrap();
        let mut player = crate::playback::Playback::new(prepared, false);
        player
            .world
            .core_mut()
            .enable_sciences(Default::default(), vec![(1, vec![], 0)])
            .unwrap();
        for _ in 0..3 {
            player.single_step();
        }
        for id in [1, 2, 1] {
            let (message, _) = input::next_idle_worker(&player).expect("idle dozer");
            assert_eq!(
                message,
                Message::CreateSelectedGroup {
                    new_group: true,
                    objects: vec![id]
                }
            );
            input::send(&mut player, message).unwrap();
            player.single_step();
        }
        input::send(
            &mut player,
            Message::DoMoveTo {
                position: [1200.0, 600.0, 40.0],
            },
        )
        .unwrap();
        player.single_step();
        assert_eq!(
            player
                .world
                .core()
                .idle_workers(1)
                .map(|o| o.actor.id)
                .collect::<Vec<_>>(),
            vec![2]
        );
        input::send(
            &mut player,
            Message::CreateSelectedGroup {
                new_group: true,
                objects: vec![3],
            },
        )
        .unwrap();
        player.single_step();
        let moab = |p: &crate::playback::Playback| {
            input::command_slots(p)
                .into_iter()
                .find(|s| s.button.upgrade.as_deref() == Some("Upgrade_AmericaMOAB"))
                .unwrap()
        };
        assert_eq!(moab(&player).availability, Availability::Restricted);
        player
            .world
            .core_mut()
            .add_science(1, "SCIENCE_DaisyCutter");
        assert_eq!(moab(&player).availability, Availability::Ready);
        assert!(
            player.world.core().garrisonable(6),
            "stock civilian garrison"
        );
        input::send(
            &mut player,
            Message::CreateSelectedGroup {
                new_group: true,
                objects: vec![4, 5],
            },
        )
        .unwrap();
        player.single_step();
        input::send(&mut player, Message::Enter { target: 6 }).unwrap();
        for _ in 0..500 {
            player.single_step();
        }
        assert_eq!(player.world.core().riders(6).len(), 2);
        // getContainerPipsToShow: ContainMax pips, both riders infantry.
        let (total, full, infantry) = player.world.core().container_pips(6).unwrap();
        assert_eq!((full, infantry), (2, 2));
        assert!(total >= full);
        input::send(
            &mut player,
            Message::CreateSelectedGroup {
                new_group: true,
                objects: vec![6],
            },
        )
        .unwrap();
        player.single_step();
        let slots = input::command_slots(&player);
        let riders: Vec<_> = slots.iter().filter(|s| s.rider.is_some()).collect();
        assert_eq!(riders.len(), 2);
        assert_ne!(riders[0].label, riders[1].label);
        for s in &riders {
            assert!(crate::scene::button_image(&player, s).is_some());
        }
        let exit = input::press_slot(&mut player, riders[0]).0.unwrap();
        input::send(&mut player, exit).unwrap();
        for _ in 0..30 {
            player.single_step();
        }
        assert_eq!(player.world.core().riders(6).len(), 1);
        let evacuate = input::command_slots(&player)
            .into_iter()
            .find(|s| s.button.command == "EVACUATE")
            .unwrap();
        let message = input::press_slot(&mut player, &evacuate).0.unwrap();
        input::send(&mut player, message).unwrap();
        for _ in 0..30 {
            player.single_step();
        }
        assert!(player.world.core().riders(6).is_empty());
    }
    /// Stock data, source-derived GarrisonContain::recalcApparentControllingPlayer: a
    /// bunker held by a lone Pathfinder keeps the neutral look (no GARRISONED model,
    /// the civilian color) for the enemy, while its owner sees it as theirs.
    #[test]
    fn stealth_garrison_keeps_its_neutral_look_for_enemies() {
        use crate::input;
        use rgenerals_sim::objects::Message;
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id: u32, player: u32, unit: &str, x: f32| {
            serde_json::json!({"id": id, "player": player, "unit": unit,
                "position": [x, 600.0, 40.0], "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}})
        };
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 1000,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [object(1, 1000, "CivilianBunker01", 700.0),
                object(2, 1, "AmericaInfantryPathfinder", 600.0)],
            "messages": [],
            "construction": {"players": [{"player": 1, "money": 0}, {"player": 2, "money": 0}],
                "shroud_disabled": true}
        }))
        .unwrap();
        let mut player = crate::playback::Playback::new(prepared, false);
        input::send(
            &mut player,
            Message::CreateSelectedGroup {
                new_group: true,
                objects: vec![2],
            },
        )
        .unwrap();
        player.single_step();
        input::send(&mut player, Message::Enter { target: 1 }).unwrap();
        for _ in 0..300 {
            player.single_step();
        }
        let core = player.world.core();
        assert_eq!(core.riders(1), [2]);
        assert_eq!(core.apparent_owner(1, Some(1)), Some(1));
        assert_eq!(core.apparent_owner(1, Some(2)), Some(1000));
        let bunker = core.object(1).unwrap();
        let bar = &player.control_bar;
        assert_eq!(
            crate::presentation::indicator_color(core, bar, Some(2), bunker),
            crate::presentation::house_of(bar, Some(2), 1000)
        );
        assert_ne!(
            crate::presentation::indicator_color(core, bar, Some(1), bunker),
            crate::presentation::house_of(bar, Some(1), 1000)
        );
    }
    /// Stock data, source-derived handleClientTurretPositioning: the battleship's
    /// AltTurret/AltTurretPitch bones (`m_turrets[1]`) pose with TURRET_ALT's angle
    /// and pitch, independently of the main turret's.
    #[test]
    fn battleship_alt_turret_poses_with_its_own_aim() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 1,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [{"id": 1, "player": 1, "unit": "AmericaVehicleBattleShip",
                "position": [600.0, 600.0, 0.0], "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}}],
            "messages": [],
            "construction": {"players": [{"player": 1, "money": 0}], "shroud_disabled": true}
        }))
        .unwrap();
        let player = crate::playback::Playback::new(prepared, false);
        let ship = player
            .templates
            .iter()
            .find(|t| t.name == "AmericaVehicleBattleShip")
            .unwrap();
        let draw = ship.draw.clone().unwrap();
        let state = &draw.condition_models[0];
        assert_eq!(
            (
                state.alt_turret.angle_bone.as_deref(),
                state.alt_turret.pitch_bone.as_deref()
            ),
            (Some("Turret02"), Some("TurretEL02"))
        );
        let model = rgenerals_assets::w3d::load(vfs, "art/w3d/avbattlesh.w3d").unwrap();
        let anim =
            super::prepare_model_anim(vfs, &model, &draw, &mut Default::default(), false).unwrap();
        let pose = anim.turrets[0].unwrap();
        let [main, alt] = pose.0.map(Option::unwrap);
        assert_eq!(
            alt.angle_pivot,
            rgenerals_assets::w3d::animation::bone_index(&model, "turret02")
        );
        assert_ne!(main.angle_pivot, alt.angle_pivot);
        let controls = pose.controls([(0.0, 0.0), (1.0, 0.25)]);
        let rotation = |pivot| controls.iter().find(|(p, _)| *p == pivot).unwrap().1;
        // TurretArtAngle 180 turns the main turret; the alt turret takes its own aim.
        assert!((rotation(main.angle_pivot)[0][0] + 1.0).abs() < 1e-5);
        assert!((rotation(alt.angle_pivot)[0][0] - 1.0f32.cos()).abs() < 1e-5);
        assert!((rotation(alt.pitch_pivot)[0][0] - 0.25f32.cos()).abs() < 1e-5);
    }
    /// Stock data: the Strategy Center's gun is an auxiliary W3DModelDraw
    /// (ABStrategy_A8) whose default state names Turret01/TurretEL, so it poses with
    /// the TurretAI angle and pitch like a body turret.
    #[test]
    fn strategy_center_gun_turret_poses() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 1,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [{"id": 1, "player": 1, "unit": "AmericaStrategyCenter",
                "position": [600.0, 600.0, 40.0], "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}}],
            "messages": [],
            "construction": {"players": [{"player": 1, "money": 0}], "shroud_disabled": true}
        }))
        .unwrap();
        let gun = prepared.control_bar.additional_draws["AmericaStrategyCenter"]
            .iter()
            .find(|d| d.model.eq_ignore_ascii_case("ABStrategy_A8"))
            .unwrap();
        let turret = gun.turret.as_ref().unwrap();
        assert_eq!(
            (turret.angle_bone.as_deref(), turret.pitch_bone.as_deref()),
            (Some("Turret01"), Some("TurretEL"))
        );
        let model = rgenerals_assets::w3d::load(vfs, "art/w3d/abstrategy_a8.w3d").unwrap();
        let anim =
            super::prepare_model_anim(vfs, &model, gun, &mut Default::default(), false).unwrap();
        let pose = anim.turrets[0].unwrap().0[0].unwrap();
        assert!(pose.angle_pivot != 0 && pose.pitch_pivot != 0);
    }
    /// Local integration: the shell map, a GAME_SHELL game, takes the detail settings'
    /// props (startNewGame): at High its removable fluff becomes logic objects, at Low
    /// client props, and with props off its trees and shrubs are skipped.
    #[test]
    fn shell_map_props_follow_the_detail_level() {
        use rgenerals_scenario::map_objects::MapProps;
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let catalog = rgenerals_assets::data::Catalog::load(vfs).unwrap();
        let (_, source) = super::shell_map(&catalog, &Default::default()).unwrap();
        assert_eq!(source["map_props"]["fluff_to_props"], false, "High");
        let map = source["terrain"]["map"].as_str().unwrap().to_owned();
        let load = |props: MapProps| {
            let mut source = source.clone();
            source["map_props"] = serde_json::to_value(props).unwrap();
            rgenerals_scenario::load_value(vfs, source)
                .unwrap()
                .map_objects
        };
        let high = load(MapProps::single_player(true, 2, false));
        let low = load(MapProps::single_player(true, 0, false));
        let bare = load(MapProps::single_player(false, 0, false));
        assert_eq!(high, load(MapProps::single_player(true, 3, true)));
        assert_eq!(low, load(MapProps::single_player(true, 3, false)));
        assert!(high > low && low > bare, "{high} {low} {bare}");
        let (decoded, _) = rgenerals_assets::map::decode(&vfs.read(&map).unwrap()).unwrap();
        let forest = |props| {
            crate::tree::Forest::load(
                &catalog,
                (&decoded.world.objects, props),
                &|_, _| 0.0,
                Default::default(),
                &mut |d| crate::tree::load_type(vfs, d),
            )
            .trees
            .len()
        };
        let off = MapProps::single_player(false, 0, false);
        assert!(forest(MapProps::default()) > 0 && forest(off) == 0);
    }
    /// Local integration: the shell map's game starts at InitialCameraPosition and its
    /// opening MOVE_CAMERA_TO script moves the camera along its path.
    /// Local integration: W3DModelDraw keeps the house color a model was made with
    /// unless its module says OkToChangeModelColor. A sedan turned car bomb (no flag)
    /// still wears its old owner's color; a hijacked Humvee takes the new owner's.
    #[test]
    fn stock_defected_models_recolor_only_when_allowed() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id: u32, owner: u32, unit: &str, at: [f32; 2]| {
            serde_json::json!({"id": id, "player": owner, "unit": unit,
                "position": [at[0], at[1], 40.0], "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}})
        };
        let message = |tick: u32, m: serde_json::Value| serde_json::json!({"tick": tick, "player": 1, "message": m});
        let source = serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 100,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [object(1, 1, "GLAInfantryTerrorist", [1600.0, 1115.0]),
                object(2, 2, "CarSedan01", [1600.0, 1150.0]),
                object(3, 1, "GLAInfantryHijacker", [1800.0, 1115.0]),
                object(4, 2, "AmericaVehicleHumvee", [1800.0, 1150.0])],
            "messages": [
                message(1, serde_json::json!({"type": "create_selected_group", "new_group": true, "objects": [1]})),
                message(2, serde_json::json!({"type": "enter", "target": 2})),
                message(3, serde_json::json!({"type": "create_selected_group", "new_group": true, "objects": [3]})),
                message(4, serde_json::json!({"type": "enter", "target": 4})),
            ],
            "construction": {"players": [{"player": 1, "money": 0}, {"player": 2, "money": 0}], "shroud_disabled": true}
        });
        let (mut player, view) = super::prepare_value(vfs, source, "hijack", false).unwrap();
        let house = |player: &crate::playback::Playback, id: u32| {
            view.object_house(player, player.world.core().object(id).unwrap())
        };
        let (sedan, humvee) = (house(&player, 2), house(&player, 4));
        assert_eq!(sedan, humvee);
        while player.world.tick() < 100 {
            player.single_step();
            house(&player, 2);
            house(&player, 4);
        }
        let core = player.world.core();
        assert_eq!(core.object(2).unwrap().actor.player, 1);
        assert_eq!(core.object(4).unwrap().actor.player, 1);
        assert_eq!(house(&player, 2), sedan);
        assert_eq!(
            house(&player, 4),
            crate::presentation::model_house(&player, 1, false)
        );
        assert_ne!(house(&player, 4), humvee);
    }
    /// Local integration: stock draws whose model or clip the original's asset manager
    /// cannot create (a box-only mine, `Model = NULL`, INI clips absent from their
    /// files) stay undrawn without a diagnostic; a localized model still loads.
    #[test]
    fn stock_models_the_original_cannot_create_are_skipped_silently() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let absent = |path: &str| {
            rgenerals_assets::w3d::absent_in_original(
                &rgenerals_assets::w3d::load(vfs, path).unwrap_err(),
            )
        };
        assert!(absent("art/w3d/examinegroup.w3d"));
        assert!(absent("art/w3d/null.w3d"));
        let bomber = rgenerals_assets::w3d::load(vfs, "art/w3d/nvcbomber_d.w3d").unwrap();
        let clip = crate::rifle::clip_path("NVCBOMBER_D.NVCBOMBER_D").unwrap();
        let error = rgenerals_assets::w3d::animation::load(vfs, &clip, &bomber).unwrap_err();
        assert!(rgenerals_assets::w3d::absent_in_original(&error));
        assert!(rgenerals_assets::w3d::load(vfs, "art/w3d/uitrst_sknp.w3d").is_ok());
    }
    /// Local integration: Shell::showShellMap leaves the shell's one AudioManager and
    /// cursors in place, so the menus keep their sounds and music.
    #[test]
    fn stock_shell_map_keeps_the_shell_audio_and_cursors() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let catalog = rgenerals_assets::data::Catalog::load(vfs).unwrap();
        let bank = super::audio::Bank::load(&catalog);
        let mut host = super::Host {
            vfs,
            export: Default::default(),
            paused: false,
            shell: None,
            app: None,
            window: None,
            renderer: None,
            audio: Some(super::audio::Audio::new(vfs, bank, false)),
            cursors: Some(Default::default()),
            controls: Default::default(),
            display: Default::default(),
            last: std::time::Instant::now(),
            next_redraw: std::time::Instant::now(),
            error: None,
            backdrop: None,
            backdrop_tried: false,
            backdrop_loading: false,
            starting: None,
            network: None,
            loader: None,
        };
        // The shell's menu sounds and cursor outlive the shell map's start.
        host.show_shell_map();
        assert!(host.backdrop.is_some());
        assert!(host.audio.is_some());
        assert!(host.cursors.is_some());
    }

    /// Local integration: a save that does not restore into its setup ("made with
    /// another setup") leaves the shell its audio and cursors, so the lobby keeps its
    /// sounds and the next game its cursors.
    #[test]
    fn a_failed_save_load_returns_the_shell_audio_and_cursors() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let catalog = rgenerals_assets::data::Catalog::load(vfs).unwrap();
        let bank = super::audio::Bank::load(&catalog);
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut host = super::Host {
            vfs,
            export: root.join("target/failed-save-load/session.json"),
            paused: false,
            shell: None,
            app: None,
            window: None,
            renderer: None,
            audio: Some(super::audio::Audio::new(vfs, bank, false)),
            cursors: Some(Default::default()),
            controls: Default::default(),
            display: Default::default(),
            last: std::time::Instant::now(),
            next_redraw: std::time::Instant::now(),
            error: None,
            backdrop: None,
            backdrop_tried: false,
            backdrop_loading: false,
            starting: None,
            network: None,
            loader: None,
        };
        let source = serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 100,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [{"player": 1, "unit": "AmericaInfantryRanger",
                "position": [500.0, 500.0, 40.0], "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}}],
            "messages": [],
        });
        let built = super::present_value(vfs, source.clone(), "save", &|_| {}).unwrap();
        let starting = super::Starting {
            source,
            name: "save".into(),
            path: "save.sav".into(),
            saved: Some("not this setup's world".into()),
            recorder: super::Recorder::None,
            fps: 30,
            campaign: None,
            failed: super::Failed::Load,
        };
        assert!(host.finish_game(starting, built).is_err());
        assert!(host.app.is_none());
        // The attempt's debug log tells why.
        let log = std::fs::read_to_string(root.join("target/failed-save-load/game.log")).unwrap();
        assert!(log.contains("T0 Loading save save failed: "), "{log}");
        assert!(host.audio.is_some());
        assert!(host.cursors.is_some());
    }

    #[test]
    fn stock_shell_map_scripts_move_the_camera() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let catalog = rgenerals_assets::data::Catalog::load(vfs).unwrap();
        let (_, source) = super::shell_map(&catalog, &Default::default()).unwrap();
        let (mut player, mut view) = super::prepare_value(vfs, source, "shell", false).unwrap();
        super::initial_camera(&player, &mut view);
        let start = view.camera.look_at();
        let initial = player
            .world
            .core()
            .named_waypoint("InitialCameraPosition")
            .unwrap();
        // The default zoom's view starts at the waypoint near the map's south edge, or
        // north of it when a higher MaxCameraHeight's wider view pushes it inside the
        // camera constraints (setCameraTransform).
        assert_eq!(start[0], initial[0]);
        assert!(start[1] >= initial[1], "{start:?} {initial:?}");
        // startNewGame's setZoomToDefault: MaxCameraHeight, not GameData CameraHeight.
        // (computed before the constraints moved the look-at point).
        let zoom = view.camera.zoom_ratio();
        assert!((zoom / view.camera.script_default_zoom(start) - 1.0).abs() < 0.01);
        // (CameraHeight alone would be a ratio of 1.)
        assert!(zoom > 1.2, "{zoom}");
        let mut camera = crate::script_camera::State::default();
        let mut moved = 0;
        for _ in 0..300 {
            player.single_step();
            let before = view.camera.look_at();
            crate::script_camera::frame(&mut camera, player.world.core(), &mut view.camera, None);
            moved += usize::from(view.camera.look_at() != before);
        }
        let engine = player.world.core().script_engine().unwrap();
        assert!(!engine.camera.is_empty());
        assert!(moved > 30, "{moved}");
    }
    /// Local integration: with UseBehindBuildingMarker, stock structures are potential
    /// occluders and SCORE units potential occludees once their safe occlusion frame
    /// (creation plus the 3 s DefaultOcclusionDelay) has come; each player with one
    /// gets a marker color, its player color at half value and half alpha.
    #[test]
    fn stock_promotion_buttons_price_and_hide_by_their_first_science() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let scenario = serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 10, "map_objects": true,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "skirmish": {"money": 10000, "players": [
                {"player": 1, "template": "FactionAmerica", "start": 1},
                {"player": 2, "template": "FactionAmerica", "start": 2}]},
            "objects": [], "messages": [],
        });
        let (mut player, _) = super::prepare_value(vfs, scenario, "promotions", false).unwrap();
        player.single_step();
        let slots = crate::input::purchase_slots(&player);
        let core = player.world.core();
        let paladin = slots
            .iter()
            .map(|(_, s)| s)
            .find(|s| s.button.name == "Command_PurchaseSciencePaladinTank")
            .unwrap();
        assert_eq!(paladin.cost, Some(core.science_cost("SCIENCE_PaladinTank")));
        assert!(paladin.cost.unwrap() > 0);
        assert_eq!(
            paladin.availability == rgenerals_sim::command::Availability::Ready,
            core.can_purchase_science(1, "SCIENCE_PaladinTank")
        );
        // Every shown button's first science has its roots.
        assert!(
            slots
                .iter()
                .all(|(_, s)| core.has_root_prerequisites(1, &s.button.sciences[0]))
        );
        let tip = crate::scene::slot_tooltip(&player, paladin, true);
        assert!(tip.cost.is_some(), "{}", tip.name);
    }
    /// Local integration: the control bar's own windows have their stock build
    /// tooltips: the NonCommand buttons' labels and descriptions, and the power
    /// window's description with the production and consumption.
    #[test]
    fn stock_control_bar_windows_have_build_tooltips() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let scenario = serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 10,
            "map_objects": true,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "skirmish": {"money": 10000, "players": [
                {"player": 1, "template": "FactionAmerica", "start": 1},
                {"player": 2, "template": "FactionAmerica", "start": 2}]},
            "objects": [], "messages": [],
        });
        let (player, _) = super::prepare_value(vfs, scenario, "tooltips", false).unwrap();
        let bar = &player.control_bar;
        for button in [
            "NonCommand_Options",
            "NonCommand_IdleWorker",
            "NonCommand_Beacon",
            "NonCommand_Communicator",
            "NonCommand_BriefingHistory",
            "NonCommand_GeneralsExperience",
            "NonCommand_UpDown",
        ] {
            assert!(bar.labels.contains_key(button), "{button}");
            assert!(bar.descriptions.contains_key(button), "{button}");
        }
        let power = crate::ingame::text(bar, "CONTROLBAR:PowerDescription");
        let text = crate::scene::printf(power, &[12.0, 7.0]);
        assert!(text.contains("12") && text.contains('7'), "{text}");
        for label in ["CONTROLBAR:Money", "CONTROLBAR:GeneralsExpDescription"] {
            assert_ne!(crate::ingame::text(bar, label), label);
        }
    }
    /// Local integration (calculateVeterancyOverlayForThing): a build button shows the
    /// rank VeterancyGainCreate would give: the Pilot always starts a Veteran, the
    /// Toxin Technical only with SCIENCE_TechnicalTraining.
    #[test]
    fn stock_build_buttons_show_the_starting_rank() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let scenario = serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 30, "map_objects": true,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "skirmish": {"money": 10000, "players": [
                {"player": 1, "template": "FactionGLAToxinGeneral", "start": 1},
                {"player": 2, "template": "FactionAmerica", "start": 2}]},
            "objects": [], "messages": [],
        });
        let (player, _) = super::prepare_value(vfs, scenario, "ranks", false).unwrap();
        let core = player.world.core();
        assert_eq!(core.creation_veterancy(1, "AmericaInfantryPilot"), 1);
        assert_eq!(core.creation_veterancy(1, "Chem_GLAVehicleTechnical"), 0);
        assert_eq!(super::scene::rank_chevron(1), Some("SSChevron1L"));
    }
    /// getCommandAvailability's FIRE_WEAPON case: Jarmen Kell's vehicle snipe button
    /// is not ready while the 30 second clip reload runs and shows its inverse clock.
    #[test]
    fn stock_vehicle_snipe_button_shows_its_reload_clock() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id: u32, player: u32, unit: &str, at: [f32; 2]| {
            serde_json::json!({"id": id, "player": player, "unit": unit,
                "position": [at[0], at[1], 40.0], "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}})
        };
        let scenario = serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 1200, "map_objects": true,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "skirmish": {"money": 0, "players": [
                {"player": 1, "template": "FactionGLA", "start": 1},
                {"player": 2, "template": "FactionAmerica", "start": 2}]},
            "objects": [
                object(900, 1, "GLAInfantryJarmenKell", [1250.0, 700.0]),
                object(901, 2, "AmericaVehicleHumvee", [1420.0, 700.0]),
            ],
            "messages": [
                {"tick": 1, "player": 1, "message": {"type": "create_selected_group", "new_group": true, "objects": [900]}},
                {"tick": 2, "player": 1, "message": {"type": "do_weapon_at_object", "slot": 1, "target": 901, "max_shots": 1}},
            ],
        });
        let (mut player, _) = super::prepare_value(vfs, scenario, "snipe", false).unwrap();
        let snipe = |player: &mut crate::playback::Playback, tick: u32| {
            while player.world.tick() < tick {
                player.single_step();
            }
            let slot = crate::input::command_slots(player)
                .into_iter()
                .find(|s| s.button.name == "Command_GLAInfantryJarmenKellSnipeVehicleAttack")
                .unwrap();
            (slot.availability, slot.clock)
        };
        let (early, late) = (snipe(&mut player, 200), snipe(&mut player, 700));
        use rgenerals_sim::command::Availability::{NotReady, Ready};
        assert_eq!(early.0, NotReady);
        assert_eq!(late.0, NotReady);
        let (early, late) = (early.1.unwrap(), late.1.unwrap());
        assert!((5.0..30.0).contains(&early) && (60.0..90.0).contains(&late));
        assert_eq!(snipe(&mut player, 1150), (Ready, None));
    }
    /// getCommandAvailability's default case leaves the hijack, car bomb and sabotage
    /// buttons available, and the Sneak Attack (SPECIAL_POWER_CONSTRUCT) is hidden
    /// until its science is bought; its press arms the tunnel's placement for the
    /// command center (`placeBuildAvailable` with `setSpecialPowerConstructionCommandButton`).
    #[test]
    fn stock_infiltrator_buttons_and_the_sneak_attack_placement() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id: u32, player: u32, unit: &str, at: [f32; 2]| {
            serde_json::json!({"id": id, "player": player, "unit": unit,
                "position": [at[0], at[1], 40.0], "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}})
        };
        let scenario = serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 100, "map_objects": true,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "skirmish": {"money": 0, "players": [
                {"player": 1, "template": "FactionGLA", "start": 1},
                {"player": 2, "template": "FactionAmerica", "start": 2}]},
            "objects": [
                object(900, 1, "GLAInfantryHijacker", [1250.0, 700.0]),
                object(901, 1, "GLAInfantryTerrorist", [1260.0, 700.0]),
                object(902, 1, "GLAInfantrySaboteur", [1270.0, 700.0]),
                object(903, 1, "GLACommandCenter", [1500.0, 900.0]),
            ],
            "messages": [
                {"tick": 1, "player": 1, "message": {"type": "create_selected_group", "new_group": true, "objects": [903]}},
            ],
        });
        let (mut player, _) = super::prepare_value(vfs, scenario, "infiltrators", false).unwrap();
        use rgenerals_sim::command::Availability::{Hidden, Ready};
        let availability = |player: &crate::playback::Playback, id: u32, name: &str| {
            let core = player.world.core();
            core.command_availability(id, core.command_button(name).unwrap())
        };
        for (id, name) in [
            (900, "Command_GLAInfantryHijack"),
            (901, "Command_GLAInfantryTerroristMakeCarBomb"),
            (902, "Command_SabotageBuilding"),
        ] {
            assert_eq!(availability(&player, id, name), Ready, "{name}");
        }
        assert_eq!(availability(&player, 903, "Command_SneakAttack"), Hidden);
        player
            .world
            .core_mut()
            .grant_science(1, "SCIENCE_SneakAttack");
        while player.world.tick() < 10 {
            player.single_step();
        }
        let slot = crate::input::command_slots(&player)
            .into_iter()
            .find(|s| s.button.name == "Command_SneakAttack")
            .unwrap();
        assert_eq!(slot.availability, Ready);
        let (message, mode) = crate::input::press_slot(&mut player, &slot);
        assert!(message.is_none());
        let Some(crate::input::Mode::Place {
            unit,
            builder,
            power,
            ..
        }) = mode
        else {
            panic!("the Sneak Attack arms a placement");
        };
        assert_eq!(
            (unit.as_str(), builder, power.as_deref()),
            (
                "GLASneakAttackTunnelNetwork",
                903,
                Some("SuperweaponSneakAttack")
            )
        );
    }
    #[test]
    fn stock_behind_building_markers_classify_occluders_and_occludees() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id: u32, player: u32, unit: &str, at: [f32; 2]| {
            serde_json::json!({"id": id, "player": player, "unit": unit,
                "position": [at[0], at[1], 40.0], "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}})
        };
        let scenario = serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 600, "map_objects": true,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "skirmish": {"money": 10000, "players": [
                {"player": 1, "template": "FactionAmerica", "start": 1},
                {"player": 2, "template": "FactionAmerica", "start": 2}]},
            "objects": [
                object(900, 1, "AmericaBarracks", [1250.0, 700.0]),
                object(901, 1, "AmericaInfantryRanger", [1300.0, 760.0]),
                object(902, 2, "AmericaInfantryRanger", [1340.0, 760.0]),
                object(903, 1, "AmericaInfantryPathfinder", [1200.0, 640.0]),
            ],
            "messages": [
                {"tick": 99, "player": 1, "message": {"type": "create_selected_group", "new_group": true, "objects": [900]}},
                {"tick": 100, "player": 1, "message": {"type": "queue_unit_create", "unit": "AmericaInfantryRanger", "production_id": 1}},
            ],
        });
        let (mut player, view) = super::prepare_value(vfs, scenario, "markers", false).unwrap();
        assert_eq!(view.occlusion["AmericaBarracks"], crate::terrain::OCCLUDER);
        assert_eq!(
            view.occlusion["AmericaInfantryRanger"],
            crate::terrain::OCCLUDEE
        );
        let roles = |player: &crate::playback::Playback| {
            let (primary, extra) = view.instances(player, None);
            let all: Vec<crate::terrain::Instance> = primary
                .into_iter()
                .chain(extra.into_iter().flatten())
                .collect();
            let count = |role: [u32; 4]| {
                all.iter()
                    .filter(|i| i.occlusion == role && i.position[1] != crate::terrain::PARKED)
                    .count()
            };
            let colors = crate::terrain::occluded_colors(&all);
            (
                count([crate::terrain::OCCLUDEE, 1, 0, 0]),
                count([crate::terrain::OCCLUDEE, 2, 0, 0]),
                count([crate::terrain::OCCLUDER, 0, 0, 0]) > 0,
                colors,
            )
        };
        // At the start the default delay counts as past.
        let (mine, theirs, occluders, colors) = roles(&player);
        assert!(mine > 0 && theirs > 0 && occluders);
        assert_eq!(colors.iter().map(|c| c.0).collect::<Vec<_>>(), [1, 2]);
        let house = crate::presentation::house(&player, 1);
        assert_eq!(
            colors[0].1,
            [house[0] * 0.5, house[1] * 0.5, house[2] * 0.5, 0.5]
        );
        // A Ranger trained from the barracks waits OcclusionDelay before its marker.
        let (mut born, mut before, mut checked) = (None, None, false);
        while player.world.tick() < 600 {
            player.single_step();
            let core = player.world.core();
            if born.is_none()
                && let Some(o) = core.objects().find(|o| {
                    o.actor.id > 903 && player.templates[o.template].name == "AmericaInfantryRanger"
                })
            {
                born = Some((core.tick(), o.occlusion_safe));
                assert_eq!(
                    o.occlusion_safe,
                    core.tick() - 1 + rgenerals_sim::objects::OCCLUSION_DELAY,
                    "created last tick"
                );
            }
            // The new Ranger's marker starts with its safe occlusion frame.
            if let Some((_, safe)) = born
                && core.tick() + 1 == safe
            {
                before = Some(roles(&player).0);
            }
            if let (Some((_, safe)), Some(before)) = (born, before)
                && core.tick() == safe
            {
                assert!(roles(&player).0 > before);
                checked = true;
            }
        }
        assert!(checked);
        // The stealthed Pathfinder's translucent look enters the stencil only.
        let (primary, extra) = view.instances(&player, None);
        let translucent = primary
            .iter()
            .chain(extra.iter().flatten())
            .filter(|i| i.occlusion == [crate::terrain::OCCLUDEE, 1, 1, 0])
            .count();
        assert!(translucent > 0);
    }
    /// Local integration: AcademyStats follows a USA skirmish. The first update records
    /// what the player owns (the start Dozer, the Barracks within five minutes), the
    /// start Command Center's GrantUpgradeCreate grants the radar, a trained Ranger
    /// ends the idle count, and the score screen's War School advice takes one tip of
    /// the first tier that has any: the first or the last applicable one as the client
    /// draws allow.
    #[test]
    fn stock_academy_stats_choose_war_school_advice() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let scenario = serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 600, "map_objects": true,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "skirmish": {"money": 10000, "players": [
                {"player": 1, "template": "FactionAmerica", "start": 1},
                {"player": 2, "template": "FactionAmerica", "start": 2}]},
            "objects": [{"id": 900, "player": 1, "unit": "AmericaBarracks",
                "position": [1250.0, 700.0, 40.0], "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}}],
            "messages": [
                {"tick": 9, "player": 1, "message": {"type": "create_selected_group", "new_group": true, "objects": [900]}},
                {"tick": 10, "player": 1, "message": {"type": "queue_unit_create", "unit": "AmericaInfantryRanger", "production_id": 1}},
            ],
        });
        let (mut player, _view) = super::prepare_value(vfs, scenario, "academy", false).unwrap();
        player.single_step();
        let local = player.local.unwrap();
        {
            let a = player.world.core().academy(local).unwrap();
            assert!(a.started && !a.unknown_side);
            assert_eq!(a.peons_built, 1, "the start Dozer");
            assert!(a.researched_radar, "the start Command Center's radar");
            assert!(a.built_barracks_within_five_minutes);
            assert_eq!((a.supply_centers_built, a.last_unit_built_frame), (0, 0));
        }
        while player.world.tick() < 600 {
            player.single_step();
        }
        let a = player.world.core().academy(local).unwrap().clone();
        assert!(a.last_unit_built_frame > 0, "the trained Ranger");
        assert!(!a.spent_cash_before_supply_center && a.upgrades_purchased == 0);
        let advice = |pick: &mut dyn FnMut(i32, i32) -> i32| {
            crate::shell::war_school_advice(&player, false, pick)
        };
        assert_eq!(
            advice(&mut |lo, _| lo).as_deref(),
            Some("ACADEMY:BuildMorePeons")
        );
        assert_eq!(
            advice(&mut |_, hi| hi).as_deref(),
            Some("ACADEMY:BuildAHero")
        );
        let text = crate::scene::bar_label(&player.control_bar, "ACADEMY:BuildAHero");
        assert!(!text.is_empty() && text != "ACADEMY:BuildAHero", "{text}");
    }
    /// Local integration: TerrainLogic::getBridgeAttackPoints on Killing Fields' train
    /// bridge puts a point half the deck's width in from each end, and
    /// Weapon::isWithinAttackRange measures a bridge victim to those points: a
    /// Crusader beside the middle of the span is out of range, one off an end in it.
    #[test]
    fn stock_bridge_attack_range_reaches_its_end_points() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let world = |objects: serde_json::Value| {
            let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
                "schema_version": 2, "rules": rgenerals_sim::RULES,
                "seed": 1, "tick_limit": 10,
                "map_objects": true,
                "terrain": {"map": "maps/killing fields/killing fields.map", "active_boundary": 0},
                "objects": objects, "messages": [],
                "construction": {"players": [{"player": 1, "money": 0}], "shroud_disabled": true}
            }))
            .unwrap();
            let mut player = crate::playback::Playback::new(prepared, false);
            player.single_step();
            player
        };
        let player = world(serde_json::json!([]));
        let [a, b] = player.world.core().bridge_attack_points(1).unwrap();
        let length = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        assert!(length > 300.0, "{a:?} {b:?}");
        let along = [(b[0] - a[0]) / length, (b[1] - a[1]) / length];
        let side = [-along[1], along[0]];
        let middle = [
            (a[0] + b[0]) / 2.0 + side[0] * 60.0,
            (a[1] + b[1]) / 2.0 + side[1] * 60.0,
        ];
        let end = [a[0] - along[0] * 100.0, a[1] - along[1] * 100.0];
        let tank = |id: u32, at: [f32; 2]| {
            serde_json::json!({"id": id, "player": 1, "unit": "AmericaTankCrusader",
                "position": [at[0], at[1], 0.0], "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}})
        };
        let player = world(serde_json::json!([tank(5000, middle), tank(5001, end)]));
        let core = player.world.core();
        assert!(
            !core.query(5000, 1).unwrap().within_range,
            "beside the middle"
        );
        assert!(
            core.query(5001, 1).unwrap().within_range,
            "off the from end"
        );
    }
    /// Local integration: a falling ClusterMinesBomb dies under HeightDieUpdate's 60,
    /// lays its ring of ChinaClusterMines and plays its GenerationFX
    /// (WeaponFX_ClusterMineImpact) on itself (GenerateMinefieldBehavior::placeMines).
    #[test]
    fn stock_cluster_mines_bomb_plays_its_generation_fx() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 300,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [{"id": 1, "player": 1, "unit": "ClusterMinesBomb",
                "position": [1000.0, 1000.0, 40.0], "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}}],
            "messages": [],
            "construction": {"players": [{"player": 1, "money": 0}], "shroud_disabled": true}
        }))
        .unwrap();
        let mut player = crate::playback::Playback::new(prepared, false);
        let mut fx = None;
        while player.world.tick() < 300 && fx.is_none() {
            player.single_step();
            let core = player.world.core();
            if core
                .effects()
                .iter()
                .any(|e| e.fx == "WeaponFX_ClusterMineImpact" && e.object == Some(1))
            {
                let mines = core
                    .objects()
                    .filter(|o| core.templates()[o.template].name == "ChinaClusterMine")
                    .count();
                fx = Some(mines);
            }
        }
        let mines = fx.expect("the GenerationFX plays");
        assert!(mines > 1, "after the mines are laid: {mines}");
    }
    /// Local integration: HelicopterSlowDeathBehavior plays FXBlade at the rotor's
    /// Propeller01 bone as the rotor flies off, FXHitGround as the shot-down Comanche lands and FXFinalBlowUp before its
    /// hull replaces it, each with its OCL.
    #[test]
    fn stock_comanche_crash_plays_its_death_fx() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id: u32, player: u32, unit: &str, at: [f32; 2]| {
            serde_json::json!({"id": id, "player": player, "unit": unit,
                "position": [at[0], at[1], 40.0], "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}})
        };
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 900,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [
                object(1, 1, "AmericaVehicleComanche", [1300.0, 1000.0]),
                object(2, 2, "AmericaPatriotBattery", [1650.0, 1000.0]),
                object(3, 2, "AmericaPowerPlant", [1800.0, 1200.0]),
            ],
            "messages": [
                {"tick": 0, "player": 1, "message": {"type": "create_selected_group", "new_group": true, "objects": [1]}},
                {"tick": 5, "player": 1, "message": {"type": "do_move_to", "position": [1445.0, 1000.0, 0.0]}},
            ],
            "construction": {"players": [{"player": 1, "money": 0}, {"player": 2, "money": 0}], "shroud_disabled": true}
        }))
        .unwrap();
        let mut player = crate::playback::Playback::new(prepared, false);
        player.world.core_mut().set_initial_health(1, 10).unwrap();
        let mut played = vec![];
        let mut blade_above = None;
        while player.world.tick() < 900 && player.world.core().object(1).is_some() {
            player.single_step();
            let core = player.world.core();
            for e in core.effects() {
                if e.fx.starts_with("FX_Helicopter") || e.fx == "FX_GroundedHelicopterBlowUp" {
                    played.push(e.fx.clone());
                }
                if e.fx == "FX_HelicopterBladeExplosion" {
                    blade_above = core.object(1).map(|o| e.position[2] - o.position[2]);
                }
            }
        }
        // The rotor's Propeller01 bone, not the copter's origin.
        let above = blade_above.expect("the blade flies off");
        assert!(above > 2.0, "blade FX {above} above the copter");
        assert_eq!(
            played,
            [
                "FX_HelicopterBladeExplosion",
                "FX_HelicopterHitGround",
                "FX_GroundedHelicopterBlowUp"
            ],
        );
    }
    /// Local integration: the Nuke Silo's door (MissileLauncherBuildingUpdate) plays
    /// DoorOpeningFX as it starts opening, runs its opening animation until one frame
    /// before the power's ready frame (setAnimationLoopDuration) and hisses
    /// (DoorOpenIdleAudio) only while open.
    #[test]
    fn stock_nuke_silo_door_plays_its_fx_loop_and_idle_sound() {
        use rgenerals_sim::objects::launcher::Door;
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id: u32, unit: &str, at: [f32; 2]| {
            serde_json::json!({"id": id, "player": 1, "unit": unit,
                "position": [at[0], at[1], 40.0], "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}})
        };
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 11000,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [object(1, "ChinaNuclearMissileLauncher", [1000.0, 1000.0]),
                object(3, "ChinaPowerPlant", [1000.0, 700.0])],
            "messages": [],
            "construction": {"players": [{"player": 1, "money": 0}], "shroud_disabled": true}
        }))
        .unwrap();
        let mut player = crate::playback::Playback::new(prepared, false);
        let mut opening = None;
        while player.world.tick() < 10900 {
            player.single_step();
            let core = player.world.core();
            let (door, frames) = core.launcher_animation(1).unwrap();
            if door == Door::Opening && opening.is_none() {
                let fx = core
                    .effects()
                    .iter()
                    .any(|e| e.fx == "ChinaNuclearMissileLauncherDoorOpen" && e.object.is_none());
                opening = Some((core.tick(), frames, fx));
            }
            assert_eq!(
                core.launcher_idle_audio(1).as_deref(),
                (door == Door::Open).then_some("BuildingNeutronMissileHiss")
            );
        }
        let (tick, frames, fx) = opening.expect("the door opens");
        assert!(fx, "DoorOpeningFX at the switch");
        assert_eq!(tick + frames, 10800, "ready frame - 1");
        assert_eq!(frames, 239);
    }
    /// Local integration: a Terrorist entering a civilian sedan plays
    /// FX_MakeCarBombSuccess on it and gives it his VisionRange
    /// (ConvertToCarBombCrateCollide::executeCrateBehavior).
    #[test]
    fn stock_car_bomb_takes_the_terrorists_vision_and_plays_its_fx() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id: u32, player: u32, unit: &str, at: [f32; 2]| {
            serde_json::json!({"id": id, "player": player, "unit": unit,
                "position": [at[0], at[1], 40.0], "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}})
        };
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 300,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [object(1, 1, "GLAInfantryTerrorist", [1000.0, 1000.0]),
                object(2, 3, "CarSedan01", [1000.0, 1150.0])],
            "messages": [
                {"tick": 1, "player": 1, "message": {"type": "create_selected_group", "new_group": true, "objects": [1]}},
                {"tick": 2, "player": 1, "message": {"type": "enter", "target": 2}},
            ],
            "construction": {"players": [{"player": 1, "money": 0}], "shroud_disabled": true}
        }))
        .unwrap();
        let mut player = crate::playback::Playback::new(prepared, false);
        let terrorist = player.world.core().vision_range(1).unwrap();
        assert_ne!(player.world.core().vision_range(2), Some(terrorist));
        let mut fx = false;
        while player.world.tick() < 300 && player.world.core().object(1).is_some() {
            player.single_step();
            fx |= (player.world.core().effects().iter())
                .any(|e| e.fx == "FX_MakeCarBombSuccess" && e.object == Some(2));
        }
        assert!(fx, "the conversion's FXList");
        assert_eq!(player.world.core().vision_range(2), Some(terrorist));
    }
    /// Local integration: a GLA player's Tunnel Network counts as a tunnel network had
    /// (recordProduction at the first update) and a Rebel entering it is recorded
    /// (TunnelContain::onContaining), so UseTunnelNetwork no longer applies.
    #[test]
    fn stock_academy_stats_record_a_tunnel_entry() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id: u32, unit: &str, at: [f32; 2]| {
            serde_json::json!({"id": id, "player": 1, "unit": unit,
                "position": [at[0], at[1], 40.0], "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}})
        };
        let scenario = serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 600, "map_objects": true,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "skirmish": {"money": 10000, "players": [
                {"player": 1, "template": "FactionGLA", "start": 1},
                {"player": 2, "template": "FactionAmerica", "start": 2}]},
            "objects": [object(900, "GLATunnelNetwork", [1250.0, 700.0]),
                object(901, "GLAInfantryRebel", [1250.0, 800.0])],
            "messages": [
                {"tick": 9, "player": 1, "message": {"type": "create_selected_group", "new_group": true, "objects": [901]}},
                {"tick": 10, "player": 1, "message": {"type": "enter", "target": 900}},
            ],
        });
        let (mut player, _view) = super::prepare_value(vfs, scenario, "academy", false).unwrap();
        player.single_step();
        let local = player.local.unwrap();
        let a = player.world.core().academy(local).unwrap();
        assert!(a.had_tunnel_network && a.units_entered_tunnel_network == 0);
        while player.world.tick() < 600 {
            player.single_step();
        }
        let a = player.world.core().academy(local).unwrap();
        assert_eq!(a.units_entered_tunnel_network, 1);
        assert_eq!((a.salvage_collected, a.vehicles_sniped), (0, 0));
    }
    /// Local integration: W3DView::pickDrawable tests the drawn geometry. A Ranger is
    /// picked through its PICKBOX (an oriented box sub-object), narrower than the
    /// footprint's 8-unit minimum; a Crusader through its hull and its barrel beyond
    /// the hull; a click beside either falls to the ground.
    #[test]
    fn stock_picking_hits_drawn_geometry() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id: u32, unit: &str, at: [f32; 2]| {
            serde_json::json!({"id": id, "player": 1, "unit": unit,
                "position": [at[0], at[1], 40.0], "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}})
        };
        let scenario = serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 100, "map_objects": true,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "skirmish": {"money": 10000, "players": [
                {"player": 1, "template": "FactionAmerica", "start": 1},
                {"player": 2, "template": "FactionAmerica", "start": 2}]},
            "objects": [
                object(900, "AmericaInfantryRanger", [1300.0, 760.0]),
                object(901, "AmericaTankCrusader", [1400.0, 760.0]),
            ],
            "messages": [],
        });
        let (mut player, mut view) = super::prepare_value(vfs, scenario, "pick", false).unwrap();
        for _ in 0..5 {
            player.single_step();
        }
        view.update_actor_poses(&player).unwrap();
        view.camera.set_look_at([1350.0, 760.0]);
        view.update_fog(&player);
        let core = player.world.core();
        let at = |id: u32, offset: [f32; 3]| {
            let p = core.object(id).unwrap().position;
            let screen = view
                .camera
                .project([p[0] + offset[0], p[2] + offset[2], p[1] + offset[1]])
                .unwrap();
            crate::input::pick(&view, &player, screen)
        };
        let sources = view.pick_sources(&player);
        // A ray straight down at an offset from the object: the drawn geometry's top.
        let top = |id: u32, dx: f32, dy: f32| {
            let p = core.object(id).unwrap().position;
            let eye = [p[0] + dx, 500.0, p[1] + dy];
            sources
                .iter()
                .filter(|s| s.id == id)
                .filter_map(|s| view.pick_distance(&player, s, eye, [0.0, -1.0, 0.0]))
                .reduce(f32::min)
                .map(|d| 500.0 - d - crate::terrain::FOOT - p[2])
        };
        // The Ranger's PICKBOX: 9.7 by 13.1 wide, its top 17.5 above the ground.
        let ranger = top(900, 0.0, 0.0).unwrap();
        assert!((17.0..18.0).contains(&ranger), "{ranger}");
        assert!(top(900, 4.0, 0.0).is_some() && top(900, 0.0, 6.0).is_some());
        for (dx, dy) in [(8.0, 0.0), (-8.0, 0.0), (0.0, 8.0), (0.0, -8.0)] {
            assert_eq!(top(900, dx, dy), None, "beside the Ranger at {dx} {dy}");
        }
        // The Crusader's hull under its turret, its barrel reaching 20 forward, and
        // nothing beside it.
        let hull = top(901, 0.0, 0.0).unwrap();
        assert!((9.0..10.5).contains(&hull), "{hull}");
        assert!(top(901, 20.0, 0.0).is_some(), "the barrel");
        assert_eq!(top(901, 0.0, 12.0), None);
        assert_eq!(top(901, -20.0, 0.0), None);
        for id in [900, 901] {
            assert_eq!(at(id, [0.0, 0.0, 4.0]), Some(crate::input::Pick::Actor(id)));
            assert!(matches!(
                at(id, [0.0, -30.0, 0.0]),
                Some(crate::input::Pick::Ground(_))
            ));
        }
    }
    /// Local integration: a stock Spy Drone's DynamicShroudClearingRangeUpdate shows
    /// every player its GridDecalTemplate as a ring of 30 additive decals while its
    /// vision grows: snapped to 23-unit cells and widening, then gone once the range
    /// is sustained. With ShroudClearingRange 0 its opacity is 0/0, which the additive
    /// diffuse turns into a constant (112, 112, 224); a full one ORs into blue.
    #[test]
    fn stock_spy_drone_grid_decals_widen_and_end() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let scenario = serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 120, "map_objects": true,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "skirmish": {"money": 10000, "players": [
                {"player": 1, "template": "FactionAmerica", "start": 1},
                {"player": 2, "template": "FactionAmerica", "start": 2}]},
            "objects": [{"id": 900, "player": 1, "unit": "AmericaVehicleSpyDrone",
                "position": [1300.0, 760.0, 40.0], "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}}],
            "messages": [],
        });
        let (mut player, _view) = super::prepare_value(vfs, scenario, "grid", false).unwrap();
        assert!(player.control_bar.decal_textures.contains("exgrid.tga"));
        let mut rings = vec![];
        while player.world.tick() < 120 {
            player.single_step();
            let core = player.world.core();
            let decals = core.radius_decals();
            let grid: Vec<_> = decals
                .iter()
                .filter(|d| d.template.texture == "exgrid.tga")
                .collect();
            if grid.is_empty() {
                continue;
            }
            assert_eq!(grid.len(), 30);
            assert!(
                grid.iter()
                    .all(|d| d.template.additive && !d.template.owner_only && d.radius == 100.0)
            );
            assert!(
                grid.iter()
                    .all(|d| d.position[0] as i32 % 23 == 0 && d.position[1] as i32 % 23 == 0)
            );
            let spread = grid
                .iter()
                .map(|d| (d.position[0] - 1300.0).hypot(d.position[1] - 760.0))
                .fold(0.0f32, f32::max);
            assert!(grid[0].opacity.unwrap().is_nan());
            rings.push((core.tick(), spread));
        }
        assert!(rings.len() > 10, "{rings:?}");
        assert!(
            rings.windows(2).all(|w| w[1].1 + 1.0 >= w[0].1),
            "{rings:?}"
        );
        assert!(rings.last().unwrap().1 > rings[0].1 + 50.0, "{rings:?}");
        assert!(
            rings.last().unwrap().0 < 100,
            "the ring ends once the range is sustained"
        );
        let grid = [32.0, 64.0, 128.0].map(|c| c / 255.0);
        assert_eq!(
            crate::particles::decal_color(grid, f32::NAN, true),
            [112.0, 112.0, 224.0, 255.0].map(|c| c / 255.0)
        );
        assert_eq!(
            crate::particles::decal_color(grid, 1.0, true),
            [0.0, 0.0, 224.0 / 255.0, 1.0]
        );
    }
    /// Local integration: the stock Spectre power shows its owner the attack area and
    /// targeting reticle decals until it departs, banks its drawn body while orbiting
    /// (calcPhysicsXformHoverOrWings), draws its gattling cannon outside the ship at
    /// the ship's logic transform (W3DDependencyModelDraw without a CHASIS bone),
    /// plays HowitzerFire with each howitzer shot and the ship's VoiceAttack when the
    /// owner redirects it. A Daisy Cutter shows its DeliveryDecal at the target until
    /// the bomber heads off the map.
    #[test]
    fn stock_spectre_shows_decals_banks_and_carries_its_gun() {
        use rgenerals_sim::objects::{Notice, SoundSource};
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id: u32, player: u32, unit: &str, at: [f32; 2]| {
            serde_json::json!({"id": id, "player": player, "unit": unit,
                "position": [at[0], at[1], 40.0], "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}})
        };
        let power = |tick: u32, kind: &str, at: [f32; 2]| {
            let name = if tick == 12 {
                "SuperweaponDaisyCutter"
            } else {
                "SuperweaponSpectreGunship"
            };
            let mut m = serde_json::json!({"type": kind, "power": name,
                "position": [at[0], at[1], 40.0], "source": 900});
            if kind == "do_special_power_at_location" {
                m["angle"] = 0.0.into();
            } else {
                m["source"] = serde_json::Value::Null;
            }
            serde_json::json!({"tick": tick, "player": 1, "message": m})
        };
        let scenario = serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 2400, "map_objects": true,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "skirmish": {"money": 10000, "players": [
                {"player": 1, "template": "FactionAmerica", "start": 1},
                {"player": 2, "template": "FactionAmerica", "start": 2}]},
            "objects": [
                object(900, 1, "AmericaCommandCenter", [1250.0, 700.0]),
                object(902, 2, "AmericaPowerPlant", [1600.0, 1000.0]),
                object(903, 2, "AmericaPowerPlant", [1740.0, 1000.0]),
            ],
            "messages": [
                {"tick": 5, "player": 1, "message": {"type": "purchase_science", "science": "SCIENCE_SpectreGunshipSolo"}},
                {"tick": 6, "player": 1, "message": {"type": "purchase_science", "science": "SCIENCE_DaisyCutter"}},
                power(11, "do_special_power_at_location", [1600.0, 1000.0]),
                power(12, "do_special_power_at_location", [1620.0, 1400.0]),
                power(360, "do_special_power_override_destination", [2100.0, 1000.0]),
            ],
        });
        let (mut player, view) = super::prepare_value(vfs, scenario, "spectre", false).unwrap();
        let promote = serde_json::json!([{"player": 1, "difficulty": "normal", "groups": [],
        "scripts": [{
            "name": "Promote", "active": true, "one_shot": true, "easy": true,
            "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
            "conditions": [[{"type": "true"}]],
            "actions": [{"type": "set_rank_level", "player": "<This Player>", "level": 8}],
            "false_actions": [],
        }]}]);
        player
            .world
            .core_mut()
            .enable_scripts(serde_json::from_value(promote).unwrap())
            .unwrap();
        player.local = Some(1);
        for texture in [
            "sccspectarg.tga",
            "sccspecret.tga",
            "sccfuelairbomb_usa.tga",
        ] {
            assert!(
                player.control_bar.decal_textures.contains(texture),
                "{texture}"
            );
        }
        let (mut howitzer, mut voice, mut most, mut checked) = (0, 0, 0.0f32, false);
        let mut delivery = 0;
        while player.world.tick() < 2400 {
            player.single_step();
            let core = player.world.core();
            if core.radius_decals().iter().any(|d| {
                (
                    d.template.texture.as_str(),
                    d.radius,
                    d.position[..2] == [1620.0, 1400.0],
                ) == ("sccfuelairbomb_usa.tga", 170.0, true)
            }) {
                delivery += 1;
            }
            for n in core.notices() {
                match n {
                    Notice::Sound {
                        source: SoundSource::PerUnit("HowitzerFire"),
                        ..
                    } => howitzer += 1,
                    Notice::LocalSound {
                        source: SoundSource::Field("VoiceAttack"),
                        owner: 1,
                        ..
                    } => voice += 1,
                    _ => {}
                }
            }
            let Some(ship) = core
                .objects()
                .find(|o| player.templates[o.template].name == "AmericaJetSpectreGunship")
            else {
                continue;
            };
            let logic = core.object_transform(ship.actor.id).unwrap();
            let drawn = player.sway.apply(ship.actor.id, logic);
            let [a, b] = [logic, drawn].map(|m| m.rotate_vector([0.0, 0.0, 1.0]));
            most = most.max(
                (a[0] * b[0] + a[1] * b[1] + a[2] * b[2])
                    .clamp(-1.0, 1.0)
                    .acos(),
            );
            if player.world.tick() == 300 {
                checked = true;
                let mut decals = core.radius_decals();
                decals.retain(|d| d.template.texture.starts_with("sccspec"));
                let shown: Vec<_> = decals
                    .iter()
                    .map(|d| {
                        (
                            d.template.texture.as_str(),
                            d.radius,
                            d.owner,
                            d.template.owner_only,
                        )
                    })
                    .collect();
                assert_eq!(
                    shown,
                    [
                        ("sccspectarg.tga", 200.0, 1, true),
                        ("sccspecret.tga", 25.0, 1, true)
                    ]
                );
                assert_eq!(decals[0].position[..2], [1600.0, 1000.0]);
                let gun = core
                    .objects()
                    .find(|o| player.templates[o.template].name == "SpectreGunshipGattlingCannon")
                    .unwrap();
                assert!(!core.enclosed(gun.actor.id));
                let (carrier, at, m) = view.attached(&player, gun).unwrap();
                assert_eq!((carrier, at), (ship.actor.id, ship.position));
                assert_eq!(
                    m.rotate_vector([1.0, 0.0, 0.0]),
                    logic.rotate_vector([1.0, 0.0, 0.0])
                );
                assert!(drawn != logic, "the ship itself banks");
            }
        }
        assert!(checked);
        assert!(delivery > 30, "{delivery}");
        assert!(most > 0.05, "{most}");
        assert!(howitzer > 0);
        assert_eq!(voice, 1);
        assert!(player.world.core().radius_decals().is_empty());
    }
    /// Local integration: a stock Comanche lifting off and flying to the side tilts
    /// its drawn body (calcPhysicsXformHoverOrWings) while the authoritative
    /// transform stays level, and the tilt settles once it hovers.
    #[test]
    fn comanche_body_sways_while_flying() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 600,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [{"id": 1, "player": 1, "unit": "AmericaVehicleComanche",
                "position": [350.0, 500.0, 40.0], "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}}],
            "messages": [
                {"tick": 0, "player": 1, "message": {"type": "create_selected_group", "new_group": true, "objects": [1]}},
                {"tick": 5, "player": 1, "message": {"type": "do_move_to", "position": [350.0, 800.0, 0.0]}},
            ],
            "construction": {"players": [{"player": 1, "money": 0}], "shroud_disabled": true}
        })).unwrap();
        let mut player = crate::playback::Playback::new(prepared, false);
        let tilt = |player: &crate::playback::Playback| {
            let core = player.world.core();
            let logic = core.object_transform(1).unwrap();
            let drawn = player.sway.apply(1, logic);
            // The drawn up axis leans away from the logic one.
            let [a, b] = [logic, drawn].map(|m| m.rotate_vector([0.0, 0.0, 1.0]));
            (a[0] * b[0] + a[1] * b[1] + a[2] * b[2])
                .clamp(-1.0, 1.0)
                .acos()
        };
        let mut most: f32 = 0.0;
        while player.world.tick() < 300 {
            player.single_step();
            most = most.max(tilt(&player));
        }
        assert!(most > 0.1, "{most}");
        while player.world.tick() < 600 {
            player.single_step();
        }
        assert!(tilt(&player) < 0.005, "{}", tilt(&player));
    }
    /// Local integration: source-derived condition matching/poses on Tournament
    /// Desert, without a window, device, game client mode or persistent scenario fixture.
    #[test]
    fn usa_condition_animations_switch_models_and_keep_actor_pose_regions() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id, unit, x| {
            serde_json::json!({
                "id": id, "player": 1, "unit": unit, "position": [x, 600.0, 40.0],
                "module_tags": null, "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
            })
        };
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 30,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [object(1, "AmericaPowerPlant", 600.0), object(2, "AmericaPowerPlant", 800.0),
                object(3, "AmericaInfantryRanger", 1000.0)], "messages": [],
            "construction": {"players": [{"player": 1, "money": 0}], "shroud_disabled": true}
        })).unwrap();
        let ranger = rgenerals_assets::w3d::load(vfs, "art/w3d/airngr_skn.w3d").unwrap();
        let map = rgenerals_assets::map::load(vfs, "maps/tournament desert/tournament desert.map")
            .unwrap();
        let mut view = crate::terrain::View::new(map, Some(ranger));
        view.set_primary_units(vec!["AmericaInfantryRanger".into()]);
        let mut player = crate::playback::Playback::new(prepared, false);
        let plant = player
            .templates
            .iter()
            .find(|t| t.name == "AmericaPowerPlant")
            .unwrap()
            .draw
            .as_ref()
            .unwrap();
        let mut names = vec![plant.model.clone()];
        names.extend(plant.condition_models.iter().map(|s| s.model.clone()));
        names.sort_by_key(|s| s.to_ascii_lowercase());
        names.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
        for name in names
            .into_iter()
            .filter(|n| !n.is_empty() && !n.eq_ignore_ascii_case("None"))
        {
            let model = rgenerals_assets::w3d::load(
                vfs,
                &format!("art/w3d/{}.w3d", name.to_ascii_lowercase()),
            )
            .unwrap();
            let unit = if name.eq_ignore_ascii_case(&plant.model) {
                "AmericaPowerPlant".into()
            } else {
                crate::terrain::condition_key("AmericaPowerPlant", &name)
            };
            let plan = crate::model::prepare(&model);
            view.static_models.push(crate::terrain::StaticModel {
                unit,
                model,
                plan,
                anim: None,
            });
        }
        super::attach_model_states(vfs, &mut player, &mut view);
        player.world.core_mut().set_initial_health(2, 25).unwrap();
        player.single_step();
        let checksum = player.world.core().checksum();
        view.update_actor_poses(&player).unwrap();
        let (_, binding) = player
            .model_states
            .iter()
            .find(|(u, _)| u == "AmericaPowerPlant")
            .unwrap();
        assert_eq!(
            binding.tracks.iter().map(|t| t.id).collect::<Vec<_>>(),
            [1, 2]
        );
        assert_eq!(
            binding
                .state(&binding.tracks[0])
                .unwrap()
                .model
                .to_ascii_lowercase(),
            "abpwrplant"
        );
        assert_eq!(
            binding
                .state(&binding.tracks[1])
                .unwrap()
                .model
                .to_ascii_lowercase(),
            "abpwrplant_e"
        );
        let (_, instances) = view.instances(&player, None);
        for (slot, m) in view
            .static_models
            .iter()
            .enumerate()
            .filter(|(_, m)| m.anim.is_some())
        {
            assert_eq!(
                instances[slot].len(),
                2,
                "{} keeps both actor indices",
                m.unit
            );
            let active: Vec<_> = instances[slot]
                .iter()
                .map(|i| i.position[1] > -1000.0)
                .collect();
            let expected = if m.model.name.eq_ignore_ascii_case("ABPWRPLANT") {
                [true, false]
            } else if m.model.name.eq_ignore_ascii_case("ABPWRPLANT_E") {
                [false, true]
            } else {
                [false, false]
            };
            assert_eq!(active, expected, "{}", m.unit);
            assert_eq!(
                m.anim.as_ref().unwrap().vertices.len(),
                m.plan.vertices.len() * 3
            );
        }
        assert_eq!(view.actor_poses.len(), 1);
        assert_eq!(view.actor_poses[0].id, 3);
        assert!(
            !view.actor_poses[0].clip.is_empty(),
            "the Ranger uses its matched idle clip"
        );
        assert_eq!(
            player.world.core().checksum(),
            checksum,
            "pose updates cannot affect simulation"
        );
        let initial = view.actor_poses[0].requested_frame;
        for _ in 0..3 {
            player.single_step();
        }
        view.update_actor_poses(&player).unwrap();
        assert_ne!(initial, view.actor_poses[0].requested_frame);
        player.restart();
        assert!(
            player
                .model_states
                .iter()
                .all(|(_, b)| b.tracks.iter().all(|t| t.frame == 0.0))
        );
        view.update_actor_poses(&player).unwrap();
        assert_eq!(view.actor_poses[0].id, 3);
        player.single_step();
        view.update_actor_poses(&player).unwrap();
        assert_eq!(view.actor_poses[0].id, 3);
        let (_, plant_binding) = player
            .model_states
            .iter()
            .find(|(u, _)| u == "AmericaPowerPlant")
            .unwrap();
        let survivor_frame = plant_binding.tracks[1].frame;
        player.world.core_mut().destroy(1).unwrap();
        player.single_step();
        view.update_actor_poses(&player).unwrap();
        let (_, plant_binding) = player
            .model_states
            .iter()
            .find(|(u, _)| u == "AmericaPowerPlant")
            .unwrap();
        assert_eq!(plant_binding.tracks.len(), 1);
        assert_eq!(plant_binding.tracks[0].id, 2);
        assert!(
            plant_binding.tracks[0].frame > survivor_frame,
            "a survivor keeps its animation time after deletion"
        );
    }

    /// Local integration: stock clips follow live power flags on Tournament Desert.
    #[test]
    fn particle_cannon_animation_pauses_and_resumes_with_power() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id, unit, x| {
            serde_json::json!({
                "id": id, "player": 1, "unit": unit, "position": [x, 600.0, 40.0],
                "module_tags": null, "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
            })
        };
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 30,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [object(1, "AmericaPowerPlant", 400.0), object(2, "AmericaPowerPlant", 600.0),
                object(3, "AmericaPowerPlant", 800.0), object(4, "AmericaParticleCannonUplink", 1000.0),
                object(5, "AmericaStrategyCenter", 1250.0)], "messages": [],
            "construction": {"players": [{"player": 1, "money": 0}], "shroud_disabled": true}
        })).unwrap();
        let mut player = crate::playback::Playback::new(prepared, false);
        let index = player
            .templates
            .iter()
            .position(|t| t.name == "AmericaParticleCannonUplink")
            .unwrap();
        let draw = player.templates[index].draw.clone().unwrap();
        assert!(
            draw.animations_require_power,
            "the source default requires power"
        );
        assert!(
            !player.control_bar.scaffolds["AmericaParticleCannonUplink"].animations_require_power
        );
        let model = rgenerals_assets::w3d::load(vfs, "art/w3d/absdilink.w3d").unwrap();
        let mut metrics = Default::default();
        super::prepare_model_anim(vfs, &model, &draw, &mut metrics, false).unwrap();
        let mut binding = crate::draw_state::Binding::new(draw, metrics, vec![index], false);
        let step = |binding: &mut crate::draw_state::Binding,
                    player: &crate::playback::Playback| {
            binding.step(
                &player.world,
                &crate::draw_state::Inputs::new(&player.world, player.local, &player.sway),
            );
            binding.tracks.iter().find(|t| t.id == 4).unwrap().frame
        };
        let start = step(&mut binding, &player);
        player.single_step();
        let before = step(&mut binding, &player);
        assert!(before > start, "the powered uplink's stock clip runs");
        player.world.core_mut().destroy(1).unwrap();
        player.single_step();
        assert!(
            player
                .world
                .core()
                .object(4)
                .unwrap()
                .disabled_types(player.world.core().tick())
                .underpowered
        );
        let checksum = player.world.core().checksum();
        assert_eq!(
            step(&mut binding, &player),
            before,
            "power loss freezes the current frame"
        );
        assert_eq!(player.world.core().checksum(), checksum);
        for _ in 0..5 {
            player.single_step();
            assert_eq!(step(&mut binding, &player), before);
        }
        player.world.core_mut().destroy(5).unwrap();
        player.single_step();
        assert!(
            !player
                .world
                .core()
                .object(4)
                .unwrap()
                .disabled_types(player.world.core().tick())
                .underpowered
        );
        assert!(
            step(&mut binding, &player) > before,
            "removing a consumer restores the loop"
        );
    }

    /// Local integration of JetAIUpdate's source-timed presentation setters.
    #[test]
    fn usa_takeoff_publishes_exhaust_and_afterburner_conditions() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id, unit, position| {
            serde_json::json!({
                "id": id, "player": 1, "unit": unit, "position": position,
                "module_tags": null, "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
            })
        };
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 1100,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [object(1, "AmericaAirfield", [450.0, 500.0, 43.75]),
                object(2, "AmericaPowerPlant", [450.0, 750.0, 41.25])],
            "messages": [
                {"tick": 0, "player": 1, "message": {"type": "create_selected_group", "new_group": true, "objects": [1]}},
                {"tick": 5, "player": 1, "message": {"type": "queue_unit_create", "unit": "AmericaJetRaptor", "production_id": 1}},
                {"tick": 780, "player": 1, "message": {"type": "create_selected_group", "new_group": true, "objects": [3]}},
                {"tick": 781, "player": 1, "message": {"type": "do_move_to", "position": [1100.0, 600.0, 0.0]}}],
            "construction": {"players": [{"player": 1, "money": 5000}], "shroud_disabled": true}
        })).unwrap();
        let mut player = crate::playback::Playback::new(prepared, false);
        let mut afterburner_seen = false;
        let mut exhaust_seen = false;
        for tick in 0..1100 {
            player.single_step();
            if let Some(object) = player.world.core().object(3) {
                let c = &object.conditions;
                if tick == 700 {
                    assert!(!c.jet_exhaust && !c.jet_afterburner, "parked aircraft");
                }
                afterburner_seen |= c.jet_afterburner;
                exhaust_seen |= c.jet_exhaust;
                if tick == 1050 {
                    assert!(
                        c.jet_exhaust && !c.jet_afterburner,
                        "airborne after takeoff exit"
                    );
                }
            }
        }
        assert!(
            afterburner_seen,
            "pause-before-takeoff enables afterburners"
        );
        assert!(exhaust_seen, "airborne motion enables exhaust");
    }

    /// Source-derived local integration of TransportContain/OpenContain and
    /// AIRappelState through the shared draw binding, including interruption.
    #[test]
    fn transport_conditions_follow_loading_doors_and_rappel_exit() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        for interrupt in [false, true] {
            let object = |id, unit, position| {
                serde_json::json!({
                    "id": id, "player": 1, "unit": unit, "position": position,
                    "module_tags": null, "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
                })
            };
            let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
                "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 1100,
                "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
                "objects": [object(1, "AmericaVehicleChinook", [520.0, 560.0, 260.0]),
                    object(2, "AmericaInfantryRanger", [640.0, 560.0, 40.0]),
                    object(10, "AmericaVehicleHumvee", [520.0, 750.0, 40.0]),
                    object(11, "AmericaInfantryRanger", [640.0, 750.0, 40.0])],
                "messages": [
                    {"tick": 1, "player": 1, "message": {"type": "create_selected_group", "new_group": true, "objects": [2]}},
                    {"tick": 2, "player": 1, "message": {"type": "enter", "target": 1}},
                    {"tick": 3, "player": 1, "message": {"type": "create_selected_group", "new_group": true, "objects": [11]}},
                    {"tick": 4, "player": 1, "message": {"type": "enter", "target": 10}},
                    {"tick": 450, "player": 1, "message": {"type": "create_selected_group", "new_group": true, "objects": [1]}},
                    {"tick": 451, "player": 1, "message": {"type": "combat_drop", "target": null, "position": [1050.0, 560.0, 40.0]}},
                    {"tick": 452, "player": 1, "message": {"type": "create_selected_group", "new_group": true, "objects": [10]}},
                    {"tick": 453, "player": 1, "message": {"type": "exit", "object": 11}}
                ],
                "construction": {"players": [{"player": 1, "money": 0}], "shroud_disabled": true}
            })).unwrap();
            let mut player = crate::playback::Playback::new(prepared, false);
            let humvee_door = player
                .templates
                .iter()
                .find(|t| t.name == "AmericaVehicleHumvee")
                .unwrap()
                .modules
                .iter()
                .find_map(|m| match &m.data {
                    rgenerals_sim::objects::ModuleData::Transport { data, .. } => {
                        Some(data.door_open_time)
                    }
                    _ => None,
                })
                .unwrap();
            let index = player
                .templates
                .iter()
                .position(|t| t.name == "AmericaInfantryRanger")
                .unwrap();
            player.bind(
                "AmericaInfantryRanger".into(),
                crate::draw_state::Binding::new(
                    player.templates[index].draw.clone().unwrap(),
                    Default::default(),
                    vec![index],
                    false,
                ),
            );
            let (mut rappelled, mut closed, mut interrupted) = (false, false, false);
            for _ in 0..1100 {
                player.single_step();
                let core = player.world.core();
                if core.tick() == 440 {
                    assert!(core.object(1).unwrap().conditions.loaded);
                    assert!(core.object(10).unwrap().conditions.loaded);
                }
                if let Some(chinook) = core.object(1) {
                    closed |= chinook.conditions.contain_door_open == Some(false);
                }
                let ranger = core.object(2).unwrap();
                if ranger.conditions.rappelling {
                    rappelled = true;
                    let binding = &player.model_states[0].1;
                    let track = binding.tracks.iter().find(|t| t.id == 2).unwrap();
                    assert!(
                        binding.states[track.current.unwrap()]
                            .flags
                            .iter()
                            .any(|f| f.iter().any(|f| f == "RAPPELLING")),
                        "stock Ranger selects its rappel clip"
                    );
                    if interrupt && !interrupted {
                        player.world.core_mut().destroy(1).unwrap();
                        interrupted = true;
                    }
                }
            }
            assert!(rappelled);
            if !interrupt {
                assert!(closed, "Chinook's exit countdown latches DOOR_1_CLOSING");
            }
            let core = player.world.core();
            assert!(
                !core.object(10).unwrap().conditions.loaded,
                "last passenger left"
            );
            assert_eq!(
                core.object(10).unwrap().conditions.contain_door_open,
                (humvee_door > 0).then_some(false),
                "ground exit follows the configured door duration"
            );
            assert!(
                !core.object(2).unwrap().conditions.rappelling,
                "landing or interruption clears RAPPELLING"
            );
            if !interrupt {
                assert!(!core.object(1).unwrap().conditions.loaded);
            }
        }
    }

    /// Local integration: a veteran's pilot switches from FREEFALL to
    /// PARACHUTING and clears both conditions when released on the ground.
    #[test]
    fn pilot_conditions_follow_canopy_opening_and_landing() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id, player, unit, position| {
            serde_json::json!({
                "id": id, "player": player, "unit": unit, "position": position,
                "module_tags": null, "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
            })
        };
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 2260,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [object(1, 1, "AmericaVehicleComanche", [350.0, 500.0, 40.0]),
                object(2, 2, "AmericaTankCrusader", [750.0, 500.0, 40.0]),
                object(3, 2, "AmericaInfantryRanger", [760.0, 650.0, 40.0]),
                object(4, 2, "AmericaInfantryRanger", [770.0, 660.0, 40.0]),
                object(5, 2, "AmericaPowerPlant", [1150.0, 750.0, 41.25]),
                object(6, 2, "AmericaPatriotBattery", [1250.0, 450.0, 40.0])],
            "messages": [
                {"tick": 0, "player": 1, "message": {"type": "create_selected_group", "new_group": true, "objects": [1]}},
                {"tick": 5, "player": 1, "message": {"type": "do_move_to", "position": [400.0, 500.0, 0.0]}},
                {"tick": 120, "player": 1, "message": {"type": "do_attack_object", "target": 2}},
                {"tick": 800, "player": 1, "message": {"type": "do_attack_object", "target": 3}},
                {"tick": 1600, "player": 1, "message": {"type": "do_move_to", "position": [1150.0, 450.0, 0.0]}}
            ],
            "construction": {"players": [{"player": 1, "money": 0}, {"player": 2, "money": 0}], "shroud_disabled": true}
        })).unwrap();
        let mut player = crate::playback::Playback::new(prepared, false);
        let (mut freefall, mut opened) = (false, false);
        for _ in 0..2260 {
            player.single_step();
            let core = player.world.core();
            if let Some(pilot) = core.object(49) {
                let c = &pilot.conditions;
                assert!(!(c.freefall && c.parachuting));
                freefall |= c.freefall;
                opened |= c.parachuting;
                if c.parachuting {
                    assert!(core.object(48).unwrap().conditions.parachuting);
                }
                if core.tick() == 2250 {
                    assert_eq!(core.contained_by(49), None);
                    assert!(!c.freefall && !c.parachuting);
                }
            }
        }
        assert!(
            freefall && opened,
            "pilot passed through both descent phases"
        );
        assert!(player.world.core().object(49).is_some());
        // The landed canopy dies (its SlowDeathBehavior sinks it).
        let chute = player.world.core().object(48);
        assert!(chute.is_none_or(|o| o.actor.health <= 0.0));
    }

    /// Local integration: the single selected War Factory with a rally point shows the
    /// RallyPointMarker there (`ControlBar::showRallyPoint`); a second selected object
    /// (no command context) hides it.
    #[test]
    fn rally_point_marker_follows_the_selected_factory() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id, unit, position| {
            serde_json::json!({
                "id": id, "player": 1, "unit": unit, "position": position,
                "module_tags": null, "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
            })
        };
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 20,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [object(1, "AmericaWarFactory", [500.0, 500.0, 40.0]),
                object(2, "AmericaInfantryRanger", [800.0, 500.0, 40.0])],
            "messages": [
                {"tick": 1, "player": 1, "message": {"type": "create_selected_group", "new_group": true, "objects": [1]}},
                {"tick": 2, "player": 1, "message": {"type": "set_rally_point", "object": 1, "position": [650.0, 300.0, 0.0]}},
                {"tick": 10, "player": 1, "message": {"type": "create_selected_group", "new_group": true, "objects": [1, 2]}}
            ],
            "construction": {"players": [{"player": 1, "money": 0}], "shroud_disabled": true}
        })).unwrap();
        let mut player = crate::playback::Playback::new(prepared, false);
        assert_eq!(player.control_bar.downwind_angle, -0.785);
        let model = rgenerals_assets::w3d::load(vfs, "art/w3d/scmrally.w3d").unwrap();
        let path = crate::rifle::clip_path("SCMRally.SCMRally").unwrap();
        let clip = rgenerals_assets::w3d::animation::load(vfs, &path, &model)
            .unwrap()
            .clip;
        assert!(clip.frame_count > 1, "the flag's looping clip");
        assert!(
            crate::model::prepare(&model)
                .batches
                .iter()
                .any(|b| b.house)
        );
        for _ in 0..5 {
            player.single_step();
        }
        let at =
            crate::terrain::rally_marker(&player).expect("the selected factory shows its flag");
        assert_eq!([at[0], at[1]], [650.0, 300.0]);
        for _ in 0..10 {
            player.single_step();
        }
        assert_eq!(crate::terrain::rally_marker(&player), None);
    }

    /// Local integration: an Airfield's rally point (ParkingPlaceBehavior::getRallyPoint)
    /// shows the RallyPointMarker like a factory's, with W3DWaypointBuffer's straight
    /// line from its HeliPark01 bone (both its exit and natural rally point).
    #[test]
    fn rally_point_marker_shows_for_a_selected_airfield() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 20,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [{"id": 1, "player": 1, "unit": "AmericaAirfield", "position": [500.0, 500.0, 40.0],
                "module_tags": null, "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}}],
            "messages": [
                {"tick": 1, "player": 1, "message": {"type": "create_selected_group", "new_group": true, "objects": [1]}},
                {"tick": 2, "player": 1, "message": {"type": "set_rally_point", "object": 1, "position": [750.0, 300.0, 0.0]}}
            ],
            "construction": {"players": [{"player": 1, "money": 0}], "shroud_disabled": true}
        })).unwrap();
        let mut player = crate::playback::Playback::new(prepared, false);
        for _ in 0..5 {
            player.single_step();
        }
        let at = crate::terrain::rally_marker(&player).expect("the selected airfield's flag");
        assert_eq!([at[0], at[1]], [750.0, 300.0]);
        let (points, nodes) = crate::terrain::selection_path(&player, false, 1).unwrap();
        assert_eq!(points.len(), 2, "{points:?}");
        assert_eq!(nodes, [points[0]]);
        assert_ne!(
            [points[0][0], points[0][1]],
            [500.0, 500.0],
            "from the pad's bone"
        );
    }

    /// Local integration: an armed FIRE_WEAPON button shows its weapon-radius cursor
    /// (`InGameUI::setRadiusCursor`): once upgraded, the Comanche rocket pods'
    /// ATTACK_SCATTER_AREA spans the tertiary weapon's ScatterRadius plus
    /// ScatterTargetScalar.
    #[test]
    fn rocket_pods_show_the_scatter_area_radius_cursor() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id, unit, position| {
            serde_json::json!({
                "id": id, "player": 1, "unit": unit, "position": position,
                "module_tags": null, "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
            })
        };
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 1300,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [object(1, "AmericaVehicleComanche", [700.0, 1000.0, 40.0]),
                object(2, "AmericaAirfield", [400.0, 1000.0, 40.0])],
            "messages": [
                {"tick": 1, "player": 1, "message": {"type": "create_selected_group", "new_group": true, "objects": [2]}},
                {"tick": 2, "player": 1, "message": {"type": "queue_upgrade", "upgrade": "Upgrade_ComancheRocketPods"}},
                {"tick": 3, "player": 1, "message": {"type": "create_selected_group", "new_group": true, "objects": [1]}}
            ],
            "construction": {"players": [{"player": 1, "money": 5000}], "shroud_disabled": true}
        })).unwrap();
        let mut player = crate::playback::Playback::new(prepared, false);
        for _ in 0..1300 {
            player.single_step();
        }
        let button = "Command_AmericaVehicleComancheFireRocketPods";
        assert_eq!(
            player.control_bar.radius_cursor_types[button],
            "ATTACK_SCATTER_AREA"
        );
        let mode = crate::input::Mode::Weapon {
            button: button.into(),
            slot: 2,
            max_shots: 0,
            at_object: true,
            at_position: true,
        };
        let (decal, radius, owner) = crate::input::radius_cursor(&player, &mode).unwrap();
        assert_eq!(radius, 50.0);
        assert_eq!(Some(owner), player.local);
        assert_eq!(
            decal.texture,
            player.control_bar.radius_cursors["ATTACK_SCATTER_AREA"].texture
        );
    }

    /// Local stock-data integration: a Tomahawk loses its visible missile while
    /// Weapon::getRemainingAmmo reports a reload, then restores it at the deadline.
    #[test]
    fn tomahawk_projectile_mesh_follows_shots_and_clip_reload() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id, player, unit, x| {
            serde_json::json!({
                "id": id, "player": player, "unit": unit, "position": [x, 600.0, 40.0],
                "module_tags": null, "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
            })
        };
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 350,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [object(1, 1, "AmericaVehicleTomahawk", 800.0), object(2, 2, "AmericaCommandCenter", 1050.0)],
            "messages": [
                {"tick": 0, "player": 1, "message": {"type": "create_selected_group", "new_group": true, "objects": [1]}},
                {"tick": 1, "player": 1, "message": {"type": "do_attack_object", "target": 2}}
            ],
            "construction": {"players": [{"player": 1, "money": 0}, {"player": 2, "money": 0}], "shroud_disabled": true}
        })).unwrap();
        let mut player = crate::playback::Playback::new(prepared, false);
        let map = rgenerals_assets::map::load(vfs, "maps/tournament desert/tournament desert.map")
            .unwrap();
        let mut view = crate::terrain::View::new(map, None);
        let model = rgenerals_assets::w3d::load(vfs, "art/w3d/avtomahawk.w3d").unwrap();
        let missile = model
            .meshes
            .iter()
            .position(|m| {
                m.name.eq_ignore_ascii_case("AVTomahawk.MISSILE")
                    || m.name.eq_ignore_ascii_case("MISSILE")
            })
            .expect("stock missile mesh");
        let plan = crate::model::prepare(&model);
        view.static_models.push(crate::terrain::StaticModel {
            unit: "AmericaVehicleTomahawk".into(),
            model,
            plan,
            anim: None,
        });
        super::attach_model_states(vfs, &mut player, &mut view);
        assert!(
            view.static_models[0].anim.is_some(),
            "feedback installs a pose sampler"
        );
        let mut reload_deadline = None;
        let mut restored = false;
        for _ in 0..320 {
            player.single_step();
            view.update_actor_poses(&player).unwrap();
            let core = player.world.core();
            let o = core.object(1).unwrap();
            let (remaining, maximum) = core.weapon_clip(1, 0).unwrap();
            assert_eq!(maximum, 1);
            let binding = &player
                .model_states
                .iter()
                .find(|(u, _)| u == "AmericaVehicleTomahawk")
                .unwrap()
                .1;
            let track = &binding.tracks[0];
            let hidden =
                crate::terrain::hidden_meshes(&view.static_models[0].model, track.visibility());
            assert_eq!(hidden[missile], remaining == 0, "tick {}", core.tick());
            if o.actor.shots == 0 {
                assert_eq!(remaining, 1);
            } else if reload_deadline.is_none() {
                assert_eq!(remaining, 0);
                assert_eq!(
                    o.actor.ammo, 1,
                    "reload already filled the internal counter"
                );
                reload_deadline = Some(o.actor.ready_at);
                assert_eq!(
                    o.actor.ready_at - (core.tick() - 1),
                    210,
                    "7000 ms at 30 Hz"
                );
            }
            if let Some(deadline) = reload_deadline {
                if core.tick() + 1 < deadline {
                    assert_eq!(
                        remaining,
                        0,
                        "reload cannot begin pre-attack early at tick {}",
                        core.tick()
                    );
                }
                if core.tick() == deadline {
                    assert_eq!(remaining, 1);
                    restored = true;
                    break;
                }
            }
        }
        assert!(reload_deadline.is_some(), "Tomahawk fired");
        assert!(restored, "missile reappears at the reload deadline");
    }

    fn lifecycle_world(
        vfs: &rgenerals_assets::vfs::VirtualFileSystem,
        fog: bool,
    ) -> (crate::playback::Playback, crate::terrain::View) {
        let object = |id, unit, position| {
            serde_json::json!({"id": id, "player": if fog && id != 1 {2} else {1}, "unit": unit, "position": position,
            "module_tags": null, "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}})
        };
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 1450,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            // Shroud off leaves fog: the construction site must be in the dozer's sight.
            "objects": [object(1, "AmericaVehicleDozer", [if fog {950.0} else {450.0}, 500.0, 40.0]),
                object(2, "AmericaWarFactory", [1050.0, 500.0, 40.0]),
                object(4, "AmericaPowerPlant", [800.0, 900.0, 40.0])],
            "messages": if fog { serde_json::json!([]) } else { serde_json::json!([
                {"tick": 0, "player": 1, "message": {"type": "create_selected_group", "new_group": true, "objects": [2]}},
                {"tick": 5, "player": 1, "message": {"type": "queue_unit_create", "unit": "AmericaVehicleHumvee", "production_id": 1}},
                {"tick": 20, "player": 1, "message": {"type": "create_selected_group", "new_group": true, "objects": [1]}},
                {"tick": 30, "player": 1, "message": {"type": "dozer_construct", "unit": "AmericaPowerPlant", "position": [600.0, 500.0, 0.0], "angle": 0.0}},
                {"tick": 400, "player": 1, "message": {"type": "do_stop"}},
                {"tick": 600, "player": 1, "message": {"type": "resume_construction", "target": 5}},
                {"tick": 1200, "player": 1, "message": {"type": "create_selected_group", "new_group": true, "objects": [5]}},
                {"tick": 1201, "player": 1, "message": {"type": "sell"}}]) },
            "construction": {"players": [{"player": 1, "money": 10000}], "shroud_disabled": true}
        })).unwrap();
        let mut player = crate::playback::Playback::new(prepared, false);
        let map = rgenerals_assets::map::load(vfs, "maps/tournament desert/tournament desert.map")
            .unwrap();
        let mut view = crate::terrain::View::new(map, None);
        for template in player.templates.iter().filter(|t| {
            [
                "AmericaVehicleDozer",
                "AmericaPowerPlant",
                "AmericaWarFactory",
                "AmericaSupplyCenter",
            ]
            .contains(&t.name.as_str())
        }) {
            let draw = template.draw.as_ref().unwrap();
            let names: std::collections::BTreeSet<_> = draw
                .condition_models
                .iter()
                .chain(&draw.transitions)
                .map(|s| s.model.to_ascii_lowercase())
                .filter(|s| !s.is_empty())
                .collect();
            for name in names {
                let model =
                    rgenerals_assets::w3d::load(vfs, &format!("art/w3d/{name}.w3d")).unwrap();
                let plan = crate::model::prepare(&model);
                view.static_models.push(crate::terrain::StaticModel {
                    unit: if name.eq_ignore_ascii_case(&draw.model) {
                        template.name.clone()
                    } else {
                        crate::terrain::condition_key(&template.name, &name)
                    },
                    model,
                    plan,
                    anim: None,
                });
            }
        }
        super::load_auxiliary_models(vfs, &player, &mut view).unwrap();
        super::attach_model_states(vfs, &mut player, &mut view);
        (player, view)
    }
    /// Local integration with source-derived snapshots; explicit door/visibility
    /// requests isolate the fog renderer from production timing.
    #[test]
    fn fog_freezes_primary_and_auxiliary_poses_after_changes_and_destruction() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let bytes = |v: &[crate::model::Vertex]| bytemuck::cast_slice::<_, u8>(v).to_vec();
        for shared in [false, true] {
            let (mut player, mut view) = lifecycle_world(vfs, true);
            if shared {
                view.model =
                    Some(rgenerals_assets::w3d::load(vfs, "art/w3d/abwarfact.w3d").unwrap());
                view.model_plan = view.model.as_ref().map(crate::model::prepare);
                view.set_primary_units(vec!["AmericaWarFactory".into()]);
                player.clear_bindings();
                super::attach_model_states(vfs, &mut player, &mut view);
            }
            player.single_step();
            view.update_actor_poses(&player).unwrap();
            assert!(matches!(
                view.ghosts.status(2),
                Some(crate::ghost::Status::Clear | crate::ghost::Status::Partial)
            ));
            player
                .world
                .core_mut()
                .set_position(1, [350.0, 500.0, 40.0])
                .unwrap();
            // UnlookPersistDuration delays the transition. Request a moving door
            // immediately before each redraw until the first frozen snapshot.
            for _ in 0..180 {
                player.single_step();
                for (unit, binding) in &mut player.model_states {
                    if !unit.starts_with("AmericaWarFactory:DRAW") {
                        continue;
                    }
                    let mut tracks = std::mem::take(&mut binding.tracks);
                    for t in &mut tracks {
                        binding.step_track(t, &["DOOR_1_OPENING"], 0.0);
                    }
                    binding.tracks = tracks;
                }
                view.update_actor_poses(&player).unwrap();
                if view.ghosts.snapshot(2).is_some() {
                    break;
                }
            }
            let frozen = view.ghosts.snapshot(2).expect("seen factory fogs").clone();
            assert!(
                frozen.draws.len() >= 2,
                "body and auxiliary door: {:?}",
                frozen.draws.iter().map(|d| d.slot).collect::<Vec<_>>()
            );
            assert_eq!(frozen.draws.iter().any(|d| d.slot.is_none()), shared);
            let expected: Vec<_> = frozen.draws.iter().map(|d| bytes(&d.vertices)).collect();
            let check = |view: &crate::terrain::View, player: &crate::playback::Playback| {
                let snapshot = view.ghosts.snapshot(2).unwrap();
                assert_eq!(
                    snapshot
                        .draws
                        .iter()
                        .map(|d| bytes(&d.vertices))
                        .collect::<Vec<_>>(),
                    expected
                );
                let (primary, extra) = view.instances(player, None);
                let frame = view.frame(player, &primary, &extra);
                let mut offsets = std::collections::BTreeMap::new();
                for draw in &snapshot.draws {
                    let (instances, vertices) = match draw.slot {
                        None => (primary.as_slice(), frame.vertices.unwrap()),
                        Some(slot) => (extra[slot].as_slice(), frame.extra_vertices[slot].unwrap()),
                    };
                    let count = snapshot
                        .draws
                        .iter()
                        .filter(|d| d.slot == draw.slot)
                        .count();
                    let offset = offsets.entry(draw.slot).or_insert(instances.len() - count);
                    let n = draw.vertices.len();
                    assert_eq!(
                        bytes(&vertices[*offset * n..(*offset + 1) * n]),
                        bytes(&draw.vertices)
                    );
                    assert_eq!(instances[*offset].position, draw.instance.position);
                    *offset += 1;
                }
            };
            check(&view, &player);
            for (unit, binding) in &mut player.model_states {
                if !unit.starts_with("AmericaWarFactory") {
                    continue;
                }
                let mut tracks = std::mem::take(&mut binding.tracks);
                for t in &mut tracks {
                    binding.step_track(t, &["DAMAGED"], 0.0);
                    t.overrides.push(("ALL".into(), true));
                    t.revision = t.revision.wrapping_add(1);
                }
                binding.tracks = tracks;
            }
            view.update_actor_poses(&player).unwrap();
            check(&view, &player);
            for _ in 0..5 {
                player.single_step();
                view.update_actor_poses(&player).unwrap();
            }
            check(&view, &player);
            view.reveal = true;
            view.update_actor_poses(&player).unwrap();
            view.reveal = false;
            view.update_actor_poses(&player).unwrap();
            check(&view, &player);
            player.world.core_mut().destroy(2).unwrap();
            player.single_step();
            view.update_actor_poses(&player).unwrap();
            check(&view, &player);
            // A save keeps the orphaned ghost; loading re-creates its draws in their
            // models' bind poses at the same places.
            let saved = serde_json::to_value(&view.ghosts).unwrap();
            let loaded = view.loaded_ghosts(serde_json::from_value(saved).unwrap());
            let snapshot = loaded.snapshot(2).expect("the orphan survives a save");
            assert_eq!(snapshot.draws.len(), frozen.draws.len());
            for (a, b) in snapshot.draws.iter().zip(&frozen.draws) {
                assert_eq!((a.slot, a.vertices.len()), (b.slot, b.vertices.len()));
                assert_eq!(a.instance.position, b.instance.position);
            }
            player
                .world
                .core_mut()
                .set_position(1, [950.0, 500.0, 40.0])
                .unwrap();
            player.single_step();
            view.update_actor_poses(&player).unwrap();
            assert!(
                view.ghosts.snapshot(2).is_none(),
                "revisited orphan disappears"
            );
            player.restart();
            view.update_actor_poses(&player).unwrap();
            assert!(
                view.ghosts.snapshot(2).is_none(),
                "restart forgets snapshots"
            );
        }
    }
    /// Source-derived lifecycle expectations on stock Tournament Desert data.
    /// The factory publishes before queue progress; an interrupted site keeps its
    /// active flags, and sale duration is applied at entry and the zero crossing.
    #[test]
    fn construction_sale_and_factory_doors_follow_source_lifecycles() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let (mut player, mut view) = lifecycle_world(vfs, false);
        let has = |s: &rgenerals_sim::objects::ConditionModel, flag: &str| {
            s.flags.iter().any(|set| set.iter().any(|f| f == flag))
        };
        let mut stopped = None;
        let mut door_states = std::collections::BTreeSet::new();
        let mut delayed_open = false;
        let mut deferred_inactive = false;
        let mut crossed_zero = false;
        let mut erected = false;
        let mut previous_sale = None;
        for tick in 1..=1450 {
            player.single_step();
            assert_eq!(player.world.tick(), tick);
            let core = player.world.core();
            let q = &core.production_report().unwrap().queues[&2];
            let door = &q.doors[0];
            let phase = &q.phase.doors[0];
            let (_, factory) = player
                .model_states
                .iter()
                .find(|(u, b)| {
                    u.starts_with("AmericaWarFactory:DRAW")
                        && b.draw
                            .condition_models
                            .iter()
                            .any(|s| has(s, "DOOR_1_OPENING"))
                })
                .unwrap();
            let ft = factory.tracks.iter().find(|t| t.id == 2).unwrap();
            let fs = factory.state(ft).unwrap();
            if door.opened != 0 && door.opened == tick - 1 {
                assert_eq!(
                    phase.opened, 0,
                    "new opening request waits for the next publication point"
                );
                assert!(!q.phase.complete);
                delayed_open = true;
            }
            let flag = if phase.opened != 0 {
                Some("DOOR_1_OPENING")
            } else if phase.wait_open != 0 {
                Some("DOOR_1_WAITING_OPEN")
            } else if phase.closed != 0 {
                Some("DOOR_1_CLOSING")
            } else {
                None
            };
            if let Some(flag) = flag {
                assert!(has(fs, flag), "tick {tick}: {flag} in {:?}", fs.flags);
                door_states.insert(flag);
            }
            if q.entries.is_empty() && q.phase.active {
                assert!(
                    phase.wait_open != 0,
                    "the last unit exits through the open door"
                );
                deferred_inactive = true;
            }
            if tick < 400 {
                let (_, scaffold) = player
                    .model_states
                    .iter()
                    .find(|(u, _)| u == "AmericaPowerPlant:SCAFFOLD")
                    .unwrap();
                erected |= scaffold.tracks.iter().any(|t| {
                    t.id == 5 && scaffold.state(t).is_some_and(|s| s.transition.is_some())
                });
            }
            if [31, 401, 600, 1000, 1202].contains(&tick) {
                let site = core
                    .construction_report()
                    .unwrap()
                    .sites
                    .get(&5)
                    .unwrap_or_else(|| {
                        panic!(
                            "tick {tick}: sites {:?}; boundaries {:?}",
                            core.construction_report().unwrap().sites,
                            core.boundaries()
                        )
                    });
                let (_, body) = player
                    .model_states
                    .iter()
                    .find(|(u, _)| u == "AmericaPowerPlant")
                    .unwrap();
                let bt = body.tracks.iter().find(|t| t.id == 5).unwrap();
                let state = body.state(bt).unwrap();
                let (_, scaffold) = player
                    .model_states
                    .iter()
                    .find(|(u, _)| u == "AmericaPowerPlant:SCAFFOLD")
                    .unwrap();
                let st = scaffold.tracks.iter().find(|t| t.id == 5).unwrap();
                let sc = scaffold.state(st).unwrap();
                match tick {
                    31 => {
                        assert!(site.awaiting);
                        assert!(has(state, "AWAITING_CONSTRUCTION"));
                        assert!(
                            sc.model.is_empty(),
                            "the scaffold's default is hidden until partial construction: {:?}",
                            sc.flags
                        );
                    }
                    401 => {
                        assert!(
                            site.active
                                && site.partial
                                && site.percent > 0.0
                                && site.percent < 100.0
                        );
                        assert!(
                            !has(state, "DAMAGED") && !has(state, "REALLYDAMAGED"),
                            "incomplete health must not choose damaged art"
                        );
                        stopped = Some(site.percent);
                        assert_eq!(sc.animation_mode, "MANUAL");
                        let clip = &scaffold.metrics[scaffold.clip(st).unwrap()];
                        assert_eq!(st.frame, clip.frames.saturating_sub(1) as f32);
                    }
                    600 => {
                        assert_eq!(site.percent, stopped.unwrap());
                        assert!(site.active && site.partial);
                    }
                    1000 => {
                        assert!(!site.under_construction);
                        assert!(sc.model.is_empty(), "completed scaffolding is invisible");
                    }
                    1202 => {
                        assert!(core.construction_percent(5) > 0.0);
                        let metrics = &scaffold.metrics[scaffold.clip(st).unwrap()];
                        let expected = metrics.frames as f32 * 1000.0 / metrics.fps as f32 / 1500.0;
                        assert!((st.multiplier - expected).abs() < 0.00001);
                    }
                    _ => unreachable!(),
                }
                let checksum = core.checksum();
                view.update_actor_poses(&player).unwrap();
                assert_eq!(player.world.core().checksum(), checksum);
            }
            let sale = core
                .selling()
                .into_iter()
                .find(|(id, _)| *id == 5)
                .map(|(_, p)| p);
            if let (Some(previous), Some(percent)) = (previous_sale, sale)
                && previous > 0.0
                && percent <= 0.0
            {
                let (_, scaffold) = player
                    .model_states
                    .iter()
                    .find(|(u, _)| u == "AmericaPowerPlant:SCAFFOLD")
                    .unwrap();
                let track = scaffold.tracks.iter().find(|t| t.id == 5).unwrap();
                let target = track
                    .pending
                    .map(|i| &scaffold.states[i])
                    .unwrap_or_else(|| scaffold.state(track).unwrap());
                assert!(
                    target.model.is_empty(),
                    "SOLD clears the partial flags and targets the invisible default"
                );
                assert!(
                    scaffold.state(track).unwrap().transition.is_some(),
                    "the stock scaffold plays its teardown transition first"
                );
                let metrics = &scaffold.metrics[scaffold.clip(track).unwrap()];
                let expected = metrics.frames as f32 * 1000.0 / metrics.fps as f32 / 1500.0;
                assert!((track.multiplier - expected).abs() < 0.00001);
                crossed_zero = true;
            }
            previous_sale = sale;
        }
        assert!(delayed_open && deferred_inactive && crossed_zero && erected);
        assert_eq!(
            door_states,
            ["DOOR_1_OPENING", "DOOR_1_WAITING_OPEN", "DOOR_1_CLOSING"]
                .into_iter()
                .collect()
        );
        assert!(
            player.world.core().object(5).is_none(),
            "sale completes without a lingering body/scaffold actor"
        );
    }

    /// Local integration frame budget: a fogged stock USA AI-versus-AI skirmish runs one
    /// frame per tick through the live game client's CPU frame path (playback, poses,
    /// instances, particle geometry, frame) and its GPU write decisions (`Uploads`).
    /// Each 30 s window prints per-phase milliseconds and write volume; the
    /// deterministic write volume and count must stay within budget. Run it after
    /// presentation changes; `perf.log` confirms the GPU side.
    #[test]
    fn skirmish_frames_stay_within_the_write_budget() {
        const TICKS: u32 = 5400;
        let Some((mut player, mut view)) = frame_cost_skirmish(TICKS) else {
            return;
        };
        let mut statics: Vec<_> = view
            .static_models
            .iter()
            .map(|m| crate::model::Uploads::new(&m.plan.vertices))
            .collect();
        let mut primary = view.model_plan.as_ref().map_or_else(Default::default, |p| {
            crate::model::Uploads::new(&p.vertices)
        });
        let mut props: Vec<_> = view
            .props
            .kinds
            .iter()
            .map(|k| crate::model::Uploads::new(&k.plan.vertices))
            .collect();
        let mut laps = crate::perf::Laps::default();
        let mut report = FrameReport::default();
        let (mut bytes, mut writes) = (0usize, 0usize);
        let (mut total_bytes, mut total_writes) = (0usize, 0usize);
        // The GPU's terrain revision and vertex bytes, as the renderer would write them.
        let mut terrain = (None, vec![]);
        while player.world.tick() < TICKS {
            player.single_step();
            laps.start();
            view.update_actor_poses(&player).unwrap();
            laps.lap_parts("poses", &mut view.laps);
            let (instances, extra) = view.frame_instances(&player, None);
            laps.lap("instances");
            let [eye, right, up] = view.camera.basis();
            let visible = view.particle_box();
            let (mut vertices, mut batches) = match &mut player.particles {
                Some(p) => {
                    let lift = crate::terrain::FOOT;
                    let (v, b, field) =
                        crate::particles::geometry(p, eye, right, up, lift, visible);
                    p.field_count = field;
                    (v, b)
                }
                None => Default::default(),
            };
            if let Some(p) = &mut player.particles {
                crate::particles::smudges(
                    p,
                    &view.camera,
                    crate::terrain::FOOT,
                    &mut vertices,
                    &mut batches,
                );
            }
            laps.lap("geometry");
            let mut frame = view.frame(&player, &instances, &extra);
            frame.particles = (&vertices, &batches);
            laps.lap("frame");
            let (mut b, mut w) = (
                frame.streamed_bytes() + frame.write_terrain(&mut terrain.0, &mut terrain.1),
                0,
            );
            for (i, u) in statics.iter_mut().enumerate() {
                if u.instances(&frame.extra[i]) {
                    (b, w) = (b + size_of_val(frame.extra[i].as_slice()), w + 1);
                }
                if let Some(v) = frame.extra_vertices[i] {
                    for r in u.pose(v, frame.extra_revisions[i], frame.extra_regions[i]) {
                        (b, w) = (b + size_of_val(&v[r]), w + 1);
                    }
                }
            }
            for (u, instances) in props.iter_mut().zip(&frame.props) {
                if u.instances(instances) {
                    (b, w) = (b + size_of_val(instances.as_slice()), w + 1);
                }
            }
            if primary.instances(frame.instances) {
                (b, w) = (b + size_of_val(frame.instances), w + 1);
            }
            if let Some(v) = frame.vertices {
                for r in primary.pose(v, None, (&[], 0)) {
                    (b, w) = (b + size_of_val(&v[r]), w + 1);
                }
            }
            laps.lap("uploads");
            report.frame(&mut player, &mut laps);
            (bytes, writes) = (bytes + b, writes + w);
            if player.world.tick() > 30 {
                (total_bytes, total_writes) = (total_bytes + b, total_writes + w);
            }
            let frames = f64::from(report.frames);
            if report.print(
                &player,
                &format!(
                    "written {:.0} KB/frame in {:.0} writes",
                    bytes as f64 / 1e3 / frames,
                    writes as f64 / frames,
                ),
            ) {
                (bytes, writes) = (0, 0);
            }
        }
        let frames = (TICKS - 30) as usize;
        let (per_frame, writes) = (total_bytes / frames, total_writes / frames);
        eprintln!("average written {per_frame} bytes in {writes} writes per frame");
        assert!(per_frame < 1_500_000, "{per_frame} bytes per frame");
        // Placements flattened terrain; partial refreshes and writes match a full one.
        assert_ne!(terrain.0.map(|t| t.0), Some(1));
        assert!(view.terrain_resampled(&player));
        assert!(terrain.1 == view.terrain_vertices());
        // Moving wheeled and tracked units re-pose every frame (W3DTruckDraw/TankDraw).
        // The writes share one staging belt, so each costs an encoder copy.
        assert!(writes < 64, "{writes} writes per frame");
    }

    /// Local integration: the presentation's reused samples change nothing. Two
    /// lockstep copies of the frame-cost skirmish, one dropping every reuse before
    /// each frame, keep the same particle bone poses, fire bones and condition
    /// states, and shadows are drawn.
    #[test]
    fn reused_bone_samples_match_fresh_ones() {
        const TICKS: u32 = 2400;
        let Some((mut reused, mut view)) = frame_cost_skirmish(TICKS) else {
            return;
        };
        let (mut fresh, fresh_view) = frame_cost_skirmish(TICKS).unwrap();
        let (mut compared, mut shadowed) = (0, 0);
        while !reused.finished() {
            fresh.particles.as_mut().unwrap().forget_samples();
            reused.single_step();
            fresh.single_step();
            let (a, b) = (
                reused.particles.as_ref().unwrap(),
                fresh.particles.as_ref().unwrap(),
            );
            let poses = |p: &crate::particles::Particles| {
                let mut v: Vec<_> = (p.models.poses.iter())
                    .map(|(id, pose)| (*id, pose.matrices()))
                    .collect();
                v.sort_by_key(|e| e.0);
                v
            };
            assert!(
                poses(a) == poses(b),
                "bone poses differ at T{}",
                reused.world.tick()
            );
            let fire = |p: &crate::particles::Particles| {
                let mut v: Vec<_> = p.models.fire.iter().map(|(k, m)| (*k, m.0)).collect();
                v.sort_by_key(|e| e.0);
                v
            };
            assert!(
                fire(a) == fire(b),
                "fire bones differ at T{}",
                reused.world.tick()
            );
            for ((_, x), (_, y)) in reused.model_states.iter().zip(&fresh.model_states) {
                let states = |b: &crate::draw_state::Binding| {
                    b.tracks
                        .iter()
                        .map(|t| (t.id, t.current))
                        .collect::<Vec<_>>()
                };
                assert_eq!(states(x), states(y));
            }
            compared += a.models.poses.len();
            view.update_actor_poses(&reused).unwrap();
            shadowed += view.shadow_volumes(&reused).len();
        }
        drop(fresh_view);
        assert!(compared > 0 && shadowed > 0);
    }

    /// Local integration GPU frame cost: the same skirmish drawn through
    /// `Renderer::draw` into an offscreen texture at the window's 1920x1200, waiting
    /// for the GPU after every frame, prints CPU, encode, submit and GPU milliseconds.
    /// Timing is printed, not asserted; without a GPU adapter it only says so.
    #[test]
    fn skirmish_frames_render_offscreen() {
        let Some((player, view)) = frame_cost_skirmish(5400) else {
            return;
        };
        match pollster::block_on(crate::render::Renderer::offscreen(1920, 1200)) {
            Ok(renderer) => draw_frames(player, view, Some(renderer)),
            Err(error) => eprintln!("no GPU adapter: {error}"),
        }
    }

    /// The game client's data for the session in `dir`: the player's overrides, and the
    /// `--mod` folder its debug log names (relative to the repository root).
    fn session_install(
        install: rgenerals_assets::install::Installation,
        dir: &std::path::Path,
    ) -> rgenerals_assets::install::Installation {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut install = install.with_overrides().unwrap();
        let log = std::fs::read_to_string(dir.join("game.log")).unwrap_or_default();
        if let Some(path) = crate::log::setup_mod(&log) {
            install = install.with_mod(&root.join(path)).unwrap();
        }
        install
    }

    /// Local integration: replays the latest game client session, the one the game client
    /// keeps in `artifacts/sessions/session.json`, to the tick it reached, through the
    /// same frame path and offscreen draw as `skirmish_frames_render_offscreen` (CPU
    /// phases only without a GPU adapter). Reproduces a reported `perf.log` headlessly
    /// with its own world, units and particles; the camera stays fixed.
    #[test]
    fn latest_session_frames_render_offscreen() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let path = root.join("artifacts/sessions/session.json");
        if !path.exists() {
            return eprintln!("no session at {}", path.display());
        }
        let install = session_install(install, path.parent().unwrap());
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        // A session from before its log named the setup may not load without it.
        let (player, view, _) = match super::present(vfs, &path) {
            Ok(built) => built,
            Err(error) => return eprintln!("cannot replay {}: {error}", path.display()),
        };
        eprintln!("replaying {} to T{}", path.display(), player.tick_limit);
        let renderer = pollster::block_on(crate::render::Renderer::offscreen(1920, 1200))
            .map_err(|error| eprintln!("no GPU adapter, CPU phases only: {error}"))
            .ok();
        draw_frames(player, view, renderer);
    }

    /// Local integration: replays the newest game client session with marks (the latest or a
    /// kept one) headlessly and writes `trace.log` beside it: for each Ctrl+Shift+M mark,
    /// the `log::TRACE_TICKS` before it, each marked object's description whenever it
    /// changes and every shot it fires. Reports when the replay's objects at a mark
    /// differ from what the live game logged there.
    #[test]
    fn latest_session_traces_marks() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        // The newest session, latest or kept, whose debug log has marks.
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let sessions = root.join("artifacts/sessions");
        let kept = std::fs::read_dir(&sessions).into_iter().flatten().flatten();
        let marked = std::iter::once(sessions.clone())
            .chain(kept.map(|e| e.path()).filter(|p| p.is_dir()))
            .filter_map(|dir| {
                let log = std::fs::read_to_string(dir.join("game.log")).ok()?;
                let modified = std::fs::metadata(dir.join("game.log"))
                    .ok()?
                    .modified()
                    .ok()?;
                (!crate::log::marks(&log).is_empty()).then_some((modified, dir, log))
            })
            .max_by_key(|m| m.0);
        let Some((_, dir, log)) = marked else {
            return eprintln!("no MARK lines in {}", sessions.display());
        };
        let path = dir.join("session.json");
        eprintln!("tracing {}", path.display());
        let marks = crate::log::marks(&log);
        let install = session_install(install, &dir);
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let scenario: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        let messages: Vec<rgenerals_sim::objects::MessageRecord> =
            serde_json::from_value(scenario["messages"].clone()).unwrap();
        // A game loaded from a save continues that save (built from the save's own
        // setup, whose tick limit is part of its identity), taking the session's later
        // commands live as the game client did.
        let loaded = log
            .lines()
            .find_map(|l| l.split_once(" Loaded save ").map(|(_, p)| p));
        let (setup, saved) = match loaded {
            Some(save) => {
                let (setup, saved) = crate::persist::read_save(&dir.join("loaded.sav")).unwrap();
                eprintln!("continuing {save}");
                (setup, Some(saved))
            }
            None => (scenario, None),
        };
        let prepared = rgenerals_scenario::load_value(vfs, setup).unwrap();
        // A save made before a setup change cannot be continued; play a new session.
        let mut world = match saved.map(|saved| prepared.initial.restore(&saved)) {
            Some(Ok(world)) => world,
            Some(Err(error)) => return eprintln!("cannot trace {}: {error}", dir.display()),
            None => prepared.initial,
        };
        let done = world.core().messages().len().min(messages.len());
        let mut pending = messages[done..].iter().peekable();
        let end = marks.iter().map(|m| m.0).max().unwrap();
        let mut traces = vec![String::new(); marks.len()];
        let mut last: Vec<std::collections::BTreeMap<u32, String>> =
            vec![Default::default(); marks.len()];
        while world.tick() < end {
            while let Some(m) = pending.next_if(|m| m.tick == world.tick()) {
                world.core_mut().queue_message(m.clone()).unwrap();
            }
            world.step(|_| {});
            let tick = world.tick();
            let views = world.ai_views().unwrap_or_default();
            for (n, (mark, ids)) in marks.iter().enumerate() {
                if tick + crate::log::TRACE_TICKS < *mark || tick > *mark {
                    continue;
                }
                let trace = &mut traces[n];
                for &id in ids {
                    let text = crate::log::describe(&world, &views, id)
                        .unwrap_or_else(|| format!("object {id} gone"));
                    if last[n].get(&id) != Some(&text) {
                        *trace += &format!("T{tick} {text}\n");
                        last[n].insert(id, text.clone());
                    }
                    if tick == *mark && !log.lines().any(|l| l == format!("T{tick} {text}")) {
                        eprintln!(
                            "mark {}: the replay differs from the live game: {text}",
                            n + 1
                        );
                    }
                }
                for line in crate::log::shots(&world, ids) {
                    *trace += &format!("T{tick} {line}\n");
                }
            }
        }
        let mut out = String::new();
        for (n, (mark, ids)) in marks.iter().enumerate() {
            out += &format!(
                "MARK {} at T{mark}: objects {ids:?}\n{}\n",
                n + 1,
                traces[n]
            );
        }
        let trace = path.with_file_name("trace.log");
        std::fs::write(&trace, out).unwrap();
        eprintln!("{} marks traced to {}", marks.len(), trace.display());
    }

    /// Steps `player` one frame per tick to its tick limit through the live CPU frame
    /// path and, with `renderer`, `Renderer::draw` waiting for the GPU, printing every
    /// 900 ticks.
    fn draw_frames(
        mut player: crate::playback::Playback,
        mut view: crate::terrain::View,
        mut renderer: Option<crate::render::Renderer>,
    ) {
        if let Some(renderer) = &mut renderer {
            eprintln!("adapter {}", renderer.adapter);
            renderer.set_terrain(&view);
            view.camera.screen = renderer.size();
        }
        let canvas = crate::render::Canvas::default();
        let mut laps = crate::perf::Laps::default();
        let mut report = FrameReport::default();
        while !player.finished() {
            player.single_step();
            laps.start();
            view.update_actor_poses(&player).unwrap();
            laps.lap_parts("poses", &mut view.laps);
            let (instances, extra) = view.frame_instances(&player, None);
            laps.lap("instances");
            let [eye, right, up] = view.camera.basis();
            let visible = view.particle_box();
            let (mut vertices, mut batches) = match &mut player.particles {
                Some(p) => {
                    let lift = crate::terrain::FOOT;
                    let (v, b, field) =
                        crate::particles::geometry(p, eye, right, up, lift, visible);
                    p.field_count = field;
                    (v, b)
                }
                None => Default::default(),
            };
            if let Some(p) = &mut player.particles {
                crate::particles::smudges(
                    p,
                    &view.camera,
                    crate::terrain::FOOT,
                    &mut vertices,
                    &mut batches,
                );
            }
            laps.lap("geometry");
            let mut frame = view.frame(&player, &instances, &extra);
            frame.particles = (&vertices, &batches);
            laps.lap("frame");
            if let Some(renderer) = &mut renderer {
                renderer.draw(&canvas, Some((&view.camera, frame))).unwrap();
                laps.lap_parts("draw", &mut renderer.laps);
                renderer.wait();
                laps.lap("gpu");
            }
            report.frame(&mut player, &mut laps);
            report.print(&player, "");
        }
    }

    /// The frame-cost benchmarks' fogged stock USA AI-versus-AI skirmish on Tournament
    /// Desert, prepared as the game client presents it; None without local game data.
    fn frame_cost_skirmish(
        ticks: u32,
    ) -> Option<(crate::playback::Playback, crate::terrain::View)> {
        let install = rgenerals_assets::install::local()?;
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let ai = |player| serde_json::json!({"player": player, "template": "FactionAmerica", "start": player, "ai": true});
        let fixture = serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": ticks,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "skirmish": {"money": 10000, "players": [ai(1), ai(2)]},
            "objects": [], "map_objects": true, "messages": []
        });
        let path = root.join(format!(
            "target/game-frame-cost-{}-{:?}.json",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::write(&path, serde_json::to_vec(&fixture).unwrap()).unwrap();
        let (player, view, _) = super::present(vfs, &path).unwrap();
        std::fs::remove_file(path).unwrap();
        Some((player, view))
    }

    /// Per-phase milliseconds per frame and the slowest frame, every 900 ticks.
    #[derive(Default)]
    struct FrameReport {
        window: crate::perf::Laps,
        frames: u32,
        worst: (
            std::time::Duration,
            u32,
            Vec<(&'static str, std::time::Duration)>,
        ),
    }
    impl FrameReport {
        /// Ends a frame: playback's phases then `laps`.
        fn frame(&mut self, player: &mut crate::playback::Playback, laps: &mut crate::perf::Laps) {
            let phases: Vec<_> = player.laps.take().into_iter().chain(laps.take()).collect();
            let spent: std::time::Duration = phases.iter().map(|p| p.1).sum();
            if spent > self.worst.0 {
                let mut top = phases.clone();
                top.sort_by_key(|p| std::cmp::Reverse(p.1));
                top.truncate(3);
                self.worst = (spent, player.world.tick(), top);
            }
            for (name, d) in phases {
                self.window.add(name, d);
            }
            self.frames += 1;
        }
        /// On every 900th tick, prints the window with `extra` and starts a new one.
        fn print(&mut self, player: &crate::playback::Playback, extra: &str) -> bool {
            if !player.world.tick().is_multiple_of(900) {
                return false;
            }
            let frames = f64::from(self.frames);
            let ms = |d: std::time::Duration| d.as_secs_f64() * 1e3;
            let phases: Vec<_> = (self.window.take().into_iter())
                .filter(|(_, d)| ms(*d) / frames >= 0.05)
                .map(|(n, d)| format!("{n} {:.2}", ms(d) / frames))
                .collect();
            let top: Vec<_> = (self.worst.2.iter())
                .map(|(n, d)| format!("{n} {:.1}", ms(*d)))
                .collect();
            eprintln!(
                "T{} objects {} | ms/frame {} | {extra} | worst T{} {:.1}ms: {}",
                player.world.tick(),
                player.world.core().objects().count(),
                phases.join(" "),
                self.worst.1,
                ms(self.worst.0),
                top.join(" "),
            );
            *self = Self::default();
            true
        }
    }

    /// Local integration: in a fogged USA AI skirmish, every change to a static model's
    /// pose vertices between frames comes with a new pose revision (and region
    /// revision), so the renderer may skip uploading models whose revision is
    /// unchanged and compare only the newer regions of the rest. Every drawn animated
    /// instance's region is current although actors pose only the condition model
    /// they select: resampling all of them from scratch reproduces it, and relighting
    /// the reused instances leaves their lights unchanged.
    #[test]
    fn pose_revisions_change_whenever_pose_vertices_do() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let player = |player, start, ai| serde_json::json!({"player": player, "template": "FactionAmerica", "start": start, "ai": ai});
        let fixture = serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 2400,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "skirmish": {"money": 10000, "players": [player(1, 1, true), player(2, 2, true)]},
            "objects": [], "map_objects": true, "messages": []
        });
        let path = root.join(format!(
            "target/game-pose-revisions-{}.json",
            std::process::id()
        ));
        std::fs::write(&path, serde_json::to_vec(&fixture).unwrap()).unwrap();
        let (mut player, mut view) = super::prepare(vfs, &path, false).unwrap();
        std::fs::remove_file(path).unwrap();
        let mut last: Vec<(Option<u64>, Option<Vec<crate::model::Vertex>>)> = vec![];
        let mut uploads: Vec<crate::model::Uploads> = vec![];
        let (mut changed, mut kept) = (0, 0);
        while player.world.tick() < 2400 {
            player.single_step();
            view.update_actor_poses(&player).unwrap();
            let (i, e) = view.frame_instances(&player, None);
            let frame = view.frame(&player, &i, &e);
            let now: Vec<_> = frame
                .extra_vertices
                .iter()
                .zip(&frame.extra_revisions)
                .map(|(v, r)| (*r, v.map(<[_]>::to_vec)))
                .collect();
            // Uploads comparing only the regions newer than their last write keep
            // the same bytes as the vertices.
            uploads.resize_with(frame.extra_vertices.len(), Default::default);
            for (slot, u) in uploads.iter_mut().enumerate() {
                if let Some(v) = frame.extra_vertices[slot] {
                    u.pose(v, frame.extra_revisions[slot], frame.extra_regions[slot]);
                    assert!(
                        bytemuck::cast_slice::<_, u8>(u.written())
                            == bytemuck::cast_slice::<_, u8>(v),
                        "slot {slot} uploads went stale at tick {}",
                        player.world.tick()
                    );
                }
            }
            for (slot, (old, new)) in last.iter().zip(&now).enumerate() {
                let bytes = |v: &Option<Vec<crate::model::Vertex>>| {
                    v.as_deref()
                        .map(bytemuck::cast_slice::<_, u8>)
                        .map(<[u8]>::to_vec)
                };
                if bytes(&old.1) != bytes(&new.1) {
                    assert_ne!(
                        old.0,
                        new.0,
                        "slot {slot} changed at tick {}",
                        player.world.tick()
                    );
                    changed += 1;
                } else if old.0 == new.0 {
                    kept += 1;
                }
            }
            last = now;
            if player.world.tick() % 300 == 0 {
                let drawn = |view: &crate::terrain::View, e: &[Vec<crate::terrain::Instance>]| {
                    let mut drawn = vec![];
                    for (slot, m) in view.static_models.iter().enumerate() {
                        let (Some(anim), n) = (&m.anim, m.plan.vertices.len()) else {
                            continue;
                        };
                        for (i, instance) in e[slot].iter().enumerate() {
                            if instance.position[1] > -50_000.0 {
                                drawn.push((slot, i, anim.vertices[i * n..(i + 1) * n].to_vec()));
                            }
                        }
                    }
                    drawn
                };
                let before = drawn(&view, &e);
                view.forget_poses();
                view.update_actor_poses(&player).unwrap();
                let (_, e) = view.frame_instances(&player, None);
                let after = drawn(&view, &e);
                assert!(!before.is_empty());
                // Lighting the posed instances again leaves them as lit once.
                let (_, fresh) = view.instances(&player, None);
                for (slot, (posed, fresh)) in e.iter().zip(&fresh).enumerate() {
                    for (a, b) in posed.iter().zip(fresh) {
                        assert_eq!(a.environment, b.environment, "slot {slot} relit");
                    }
                }
                for ((slot, i, old), (_, _, new)) in before.iter().zip(&after) {
                    assert!(
                        bytemuck::cast_slice::<_, u8>(old) == bytemuck::cast_slice::<_, u8>(new),
                        "{} actor {i} drew a stale pose at tick {}",
                        view.static_models[*slot].unit,
                        player.world.tick()
                    );
                }
                assert_eq!(before.len(), after.len());
            }
        }
        assert!(
            changed > 0 && kept > changed,
            "{changed} changed, {kept} skipped"
        );
    }

    /// Local integration: stock SubObjectsUpgrade loads override condition hides,
    /// including primary geometry, damaged-model geometry and their posed shadows.
    #[test]
    fn upgrade_subobjects_follow_each_actor_across_model_changes_and_shadows() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id, x| {
            serde_json::json!({
                "id": id, "player": 1, "unit": "GLAVehicleBombTruck", "position": [x, 600.0, 40.0],
                "module_tags": null, "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
            })
        };
        let fixture = serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 320,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [object(1, 600.0), object(2, 900.0)],
            "messages": [
                {"tick": 0, "player": 1, "message": {"type": "create_selected_group", "new_group": true, "objects": [1]}},
                {"tick": 1, "player": 1, "message": {"type": "queue_upgrade", "upgrade": "Upgrade_GLABombTruckBioBomb"}},
                {"tick": 160, "player": 1, "message": {"type": "queue_upgrade", "upgrade": "Upgrade_GLABombTruckHighExplosiveBomb"}}],
            "construction": {"players": [{"player": 1, "money": 3000}], "shroud_disabled": true}
        });
        let path = root.join(format!(
            "target/game-subobjects-{}.json",
            std::process::id()
        ));
        std::fs::write(&path, serde_json::to_vec(&fixture).unwrap()).unwrap();
        let (mut player, mut view) = super::prepare(vfs, &path, false).unwrap();
        std::fs::remove_file(path).unwrap();
        let catalog = rgenerals_assets::data::Catalog::load(vfs).unwrap();
        view.casters = crate::shadow::casters(&catalog, &player.templates, &mut |model| {
            rgenerals_assets::w3d::load(vfs, &format!("art/w3d/{model}.w3d")).ok()
        });
        view.slot_casters = crate::shadow::slot_casters(&view, &player.templates);
        let check = |player: &crate::playback::Playback, view: &crate::terrain::View, id, load| {
            let object = player.world.core().object(id).unwrap();
            let (_, shadow) = view
                .actor_shadow_pose(player, object)
                .expect("posed shadow");
            let (model, plan, vertices) = if id == 1 && player.world.tick() >= 153 {
                let slot = view
                    .static_models
                    .iter()
                    .find(|m| m.unit.ends_with(":@uvbmbtruk_d"))
                    .unwrap();
                (
                    &slot.model,
                    &slot.plan,
                    slot.anim.as_ref().unwrap().vertices.as_slice(),
                )
            } else {
                (
                    view.model.as_ref().unwrap(),
                    view.model_plan.as_ref().unwrap(),
                    view.animated_vertices().unwrap(),
                )
            };
            let n = plan.vertices.len();
            let region = if id == 2 {
                &vertices[n..2 * n]
            } else {
                &vertices[..n]
            };
            let mut loads = 0;
            for (i, mesh) in model.meshes.iter().enumerate() {
                let name = mesh.name.rsplit('.').next().unwrap();
                if let Some(index) = name.to_ascii_lowercase().strip_prefix("bombload") {
                    loads += 1;
                    let hidden = index.parse::<u32>().unwrap() != load;
                    assert_eq!(
                        shadow.hidden[i],
                        hidden,
                        "tick {} actor {id} {name} shadow",
                        player.world.tick()
                    );
                    let positions: Vec<_> = crate::model::mesh_positions(region, i).collect();
                    assert!(!positions.is_empty(), "{name} has uploaded vertices");
                    assert_eq!(
                        positions.iter().all(|p| *p == [0.0; 3]),
                        hidden,
                        "tick {} actor {id} {name} geometry",
                        player.world.tick()
                    );
                }
            }
            assert_eq!(loads, 4, "all stock load meshes are checked");
        };
        for tick in 1..=312 {
            player.single_step();
            if tick >= 153 {
                // Synthetic damage-condition input after the first stock upgrade:
                // exercise model replacement without adding a combat setup.
                let (_, binding) = player
                    .model_states
                    .iter_mut()
                    .find(|(unit, _)| unit == "GLAVehicleBombTruck")
                    .unwrap();
                let at = binding.tracks.iter().position(|t| t.id == 1).unwrap();
                let mut track = binding.tracks[at].clone();
                binding.step_track(&mut track, &["REALLYDAMAGED"], 0.0);
                binding.tracks[at] = track;
            }
            view.update_actor_poses(&player).unwrap();
            if [1, 150, 152, 154, 312].contains(&tick) {
                check(
                    &player,
                    &view,
                    1,
                    if tick < 152 {
                        1
                    } else if tick < 312 {
                        2
                    } else {
                        4
                    },
                );
                check(&player, &view, 2, 1);
            }
        }
    }

    /// Synthetic skirmish setup with stock data, not a shipped scenario (D35).
    /// prepare() is CPU-only: no EventLoop, window, device or GPU.
    #[test]
    fn other_shipped_skirmishes_prepare() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        for name in [
            "skirmish-play-china",
            "skirmish-play-gla",
            "skirmish-play-green-pastures",
        ] {
            let path = root.join(format!("scenarios/{name}.json"));
            if let Err(error) = super::prepare(vfs, &path, false) {
                panic!("{name}: {error}");
            }
        }
    }

    /// Local integration: a stock Dozer driving spins its W3DTruckDraw TIRE bones and
    /// a Crusader scrolls its AVLeopard TREADSL/TREADSR UVs (W3DTankDraw), whose own
    /// linear offset scrolling stops; both stand still before the move.
    #[test]
    fn dozer_tires_spin_and_crusader_treads_scroll_while_driving() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let path = root.join(format!("target/game-vehicles-{}.json", std::process::id()));
        let object = |id, unit, x| {
            serde_json::json!({"id": id, "player": 1, "unit": unit, "position": [x, 500.0, 40.0],
                "module_tags": null, "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}})
        };
        let fixture = serde_json::json!({
            "schema_version":2,"rules":rgenerals_sim::RULES,"seed":1,"tick_limit":200,
            "terrain":{"map":"maps/tournament desert/tournament desert.map","active_boundary":0},
            // The Ranger takes the shared skinned model; both vehicles draw as static models.
            "objects":[object(1, "AmericaVehicleDozer", 350.0), object(2, "AmericaTankCrusader", 450.0),
                object(3, "AmericaInfantryRanger", 550.0)],
            "messages":[
                {"tick":0,"player":1,"message":{"type":"create_selected_group","new_group":true,"objects":[1, 2]}},
                {"tick":30,"player":1,"message":{"type":"do_move_to","position":[400.0, 900.0, 0.0]}}],
            "construction":{"players":[{"player":1,"money":0}],"shroud_disabled":true},
            "expect":[]
        });
        std::fs::write(&path, serde_json::to_vec(&fixture).unwrap()).unwrap();
        let (mut player, mut view) = super::prepare(vfs, &path, false).unwrap();
        std::fs::remove_file(path).unwrap();
        let mesh = |view: &crate::terrain::View, unit: &str, name: &str| {
            let m = view.static_models.iter().find(|m| m.unit == unit).unwrap();
            m.model
                .meshes
                .iter()
                .position(|x| x.name.split_once('.').is_some_and(|(_, n)| n == name))
                .unwrap()
        };
        let tire = mesh(&view, "AmericaVehicleDozer", "TIRE01");
        let treads = [
            mesh(&view, "AmericaTankCrusader", "TREADSL01"),
            mesh(&view, "AmericaTankCrusader", "TREADSR01"),
        ];
        // Region 0 of each model: the only actor drawing it.
        let region = |view: &crate::terrain::View, unit: &str| {
            let m = view.static_models.iter().find(|m| m.unit == unit).unwrap();
            let count = m.plan.vertices.len();
            (
                m.anim.as_ref().unwrap().vertices[..count].to_vec(),
                m.plan.clone(),
            )
        };
        let tire_at = |view: &crate::terrain::View| {
            let (vertices, _) = region(view, "AmericaVehicleDozer");
            crate::model::mesh_positions(&vertices, tire).collect::<Vec<_>>()
        };
        let tread_uvs = |view: &crate::terrain::View| {
            let (vertices, plan) = region(view, "AmericaTankCrusader");
            treads.map(|t| {
                let posed: Vec<_> = crate::model::mesh_uvs(&vertices, t).collect();
                let base: Vec<_> = crate::model::mesh_uvs(&plan.vertices, t).collect();
                posed[0][0] - base[0][0]
            })
        };
        let (_, plan) = region(&view, "AmericaTankCrusader");
        assert!(
            plan.batches
                .iter()
                .filter(|b| b.mapper.kind == 4)
                .all(|b| b.mapper.rate == [0.0; 2]),
            "the tank draw stops the treads' own scrolling"
        );
        for _ in 0..25 {
            player.single_step();
        }
        view.update_actor_poses(&player).unwrap();
        let (parked, still) = (tire_at(&view), tread_uvs(&view));
        assert_eq!(still, [0.0; 2]);
        for _ in 0..90 {
            player.single_step();
        }
        view.update_actor_poses(&player).unwrap();
        assert_ne!(tire_at(&view), parked, "the tire turned");
        let [left, right] = tread_uvs(&view);
        assert!(left != 0.0 && right != 0.0, "{left} {right}");
    }

    /// Local integration: a stock Humvee and Crusader driving on Tournament Desert
    /// sway their drawn chassis (calcPhysicsXformWheels/Treads through
    /// applyPhysicsXform) while the logic transform stays level, the Humvee's
    /// suspension gives its tires height offsets, its daytime HEADLIGHT01 stays hidden
    /// (hideAllHeadlights) and its TOW state turns TurretUp01 (the state's own
    /// Turret bone).
    #[test]
    fn humvee_suspension_crusader_chassis_and_state_turret() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let path = root.join(format!(
            "target/game-suspension-{}.json",
            std::process::id()
        ));
        let object = |id, unit, x| {
            serde_json::json!({"id": id, "player": 1, "unit": unit, "position": [x, 500.0, 40.0],
                "module_tags": null, "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}})
        };
        let fixture = serde_json::json!({
            "schema_version":2,"rules":rgenerals_sim::RULES,"seed":1,"tick_limit":200,
            "terrain":{"map":"maps/tournament desert/tournament desert.map","active_boundary":0},
            // The Crusader takes the shared primary model; the Humvee draws static.
            "objects":[object(1, "AmericaTankCrusader", 450.0), object(2, "AmericaVehicleHumvee", 350.0)],
            "messages":[
                {"tick":0,"player":1,"message":{"type":"create_selected_group","new_group":true,"objects":[1, 2]}},
                {"tick":5,"player":1,"message":{"type":"do_move_to","position":[600.0, 900.0, 0.0]}}],
            "construction":{"players":[{"player":1,"money":0}],"shroud_disabled":true},
            "expect":[]
        });
        std::fs::write(&path, serde_json::to_vec(&fixture).unwrap()).unwrap();
        let (mut player, mut view) = super::prepare(vfs, &path, false).unwrap();
        std::fs::remove_file(path).unwrap();
        let tilted = |player: &crate::playback::Playback, id| {
            let core = player.world.core();
            let o = core.object(id).unwrap();
            let logic =
                rgenerals_sim::matrix::Matrix::from_yaw(o.position, core.orientation(id).unwrap());
            let drawn = player.sway.apply(id, logic);
            (0..3).any(|r| (0..4).any(|c| (drawn.0[r][c] - logic.0[r][c]).abs() > 1e-4))
        };
        let (mut humvee, mut crusader, mut tires) = (false, false, false);
        for _ in 0..150 {
            player.single_step();
            humvee |= tilted(&player, 2);
            crusader |= tilted(&player, 1);
            tires |= player.sway.wheels(2).is_some_and(|w| {
                [w.front_left, w.front_right, w.rear_left, w.rear_right]
                    .iter()
                    .any(|h| *h != 0.0)
            });
        }
        assert!(humvee && crusader && tires, "{humvee} {crusader} {tires}");
        assert!(
            player.sway.wheels(1).is_some(),
            "treads allocate loco info too"
        );
        view.update_actor_poses(&player).unwrap();
        let m = view
            .static_models
            .iter()
            .find(|m| m.unit == "AmericaVehicleHumvee")
            .unwrap();
        let headlight = m
            .model
            .meshes
            .iter()
            .position(|x| x.name.ends_with(".HEADLIGHT01"))
            .unwrap();
        let count = m.plan.vertices.len();
        let region = &m.anim.as_ref().unwrap().vertices[..count];
        assert!(crate::model::mesh_positions(region, headlight).all(|p| p == [0.0; 3]));
        let binding = player.binding("AmericaVehicleHumvee").unwrap();
        let (i, tow) = binding
            .states
            .iter()
            .enumerate()
            .find(|(_, s)| s.flags == [vec!["WEAPONSET_PLAYER_UPGRADE".to_owned()]])
            .unwrap();
        assert_eq!(tow.turret.angle_bone.as_deref(), Some("TurretUp01"));
        let turrets = &m.anim.as_ref().unwrap().turrets;
        let up = rgenerals_assets::w3d::animation::bone_index(&m.model, "TurretUp01");
        assert_eq!(turrets[i].unwrap().0[0].unwrap().angle_pivot, up);
        assert_ne!(turrets[0].unwrap().0[0].unwrap().angle_pivot, up);
    }

    /// Stock data with source-derived PowerPlantUpdate: Advanced Control Rods set
    /// POWER_PLANT_UPGRADING, whose ABPWRPLANT_A1 clip plays once from its first frame
    /// (START_FRAME_FIRST) for RodsExtendTime (18 frames); then POWER_PLANT_UPGRADED
    /// holds the last frame (MANUAL, START_FRAME_LAST). A damaged plant's rods module
    /// picks its own damaged model.
    #[test]
    fn control_rods_extend_after_the_upgrade() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let path = root.join(format!("target/game-rods-{}.json", std::process::id()));
        let plant = |id, x| {
            serde_json::json!({"id":id,"player":1,"unit":"AmericaPowerPlant",
            "position":[x,600.0,40.0],"module_tags":null,
            "aim_inputs":{"relative_angle":0.0,"aim_delta":0.0,"preventing_aim":false}})
        };
        let fixture = serde_json::json!({
            "schema_version":2,"rules":rgenerals_sim::RULES,"seed":1,"tick_limit":1000,
            "terrain":{"map":"maps/tournament desert/tournament desert.map","active_boundary":0},
            "objects":[plant(1, 600.0), plant(2, 800.0)],
            "messages":[
                {"tick":0,"player":1,"message":{"type":"create_selected_group","new_group":true,"objects":[1]}},
                {"tick":1,"player":1,"message":{"type":"queue_upgrade","upgrade":"Upgrade_AmericaAdvancedControlRods"}}],
            "construction":{"players":[{"player":1,"money":5000}],"shroud_disabled":true},
            "expect":[]
        });
        std::fs::write(&path, serde_json::to_vec(&fixture).unwrap()).unwrap();
        let (mut player, _view) = super::prepare(vfs, &path, false).unwrap();
        std::fs::remove_file(path).unwrap();
        player.world.core_mut().set_initial_health(2, 40).unwrap();
        let k = player.control_bar.additional_draws["AmericaPowerPlant"]
            .iter()
            .position(|d| d.model.eq_ignore_ascii_case("ABPWRPLANT_A1"))
            .expect("the rods module");
        // The rods need no static LOD; the build-up scaffold MinLODRequired MEDIUM.
        assert_eq!(
            player.control_bar.additional_draws["AmericaPowerPlant"][k].min_lod,
            0
        );
        assert_eq!(player.control_bar.scaffolds["AmericaPowerPlant"].min_lod, 1);
        let key = format!("AmericaPowerPlant:DRAW{k}");
        let state = |player: &crate::playback::Playback, id| {
            let binding = player.binding(&key).unwrap();
            let track = binding.tracks.iter().find(|t| t.id == id).unwrap();
            let s = binding.state(track).unwrap();
            (
                s.flags[0].join(" "),
                s.model.to_ascii_uppercase(),
                track.frame,
            )
        };
        let mut seen: Vec<(String, u32)> = vec![];
        let mut last_frame = 0.0;
        for _ in 0..1000 {
            player.single_step();
            let (flags, model, frame) = state(&player, 1);
            assert_eq!(model, "ABPWRPLANT_A1");
            match seen.last_mut() {
                Some((f, n)) if *f == flags => *n += 1,
                _ => seen.push((flags.clone(), 1)),
            }
            if flags == "POWER_PLANT_UPGRADING" {
                assert!(frame >= last_frame, "the clip plays forward");
            }
            last_frame = frame;
            let (_, damaged, _) = state(&player, 2);
            assert_eq!(damaged, "ABPWRPLANT_A1D");
        }
        let names: Vec<&str> = seen.iter().map(|(f, _)| f.as_str()).collect();
        assert_eq!(
            names,
            ["", "POWER_PLANT_UPGRADING", "POWER_PLANT_UPGRADED"],
            "{seen:?}"
        );
        assert_eq!(seen[1].1, 18, "RodsExtendTime");
        let core = player.world.core();
        let o = core.object(1).unwrap();
        assert!(o.conditions.power_plant_upgraded && !o.conditions.power_plant_upgrading);
    }

    #[test]
    fn stock_team_catalog_prepares_without_changing_the_authoritative_world() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let path = root.join(format!(
            "target/game-team-preparation-{}.json",
            std::process::id()
        ));
        let fixture = serde_json::json!({
            "schema_version":2,"rules":rgenerals_sim::RULES,"seed":7,"tick_limit":30,"objects":[],"messages":[],"map_objects":true,
            "terrain":{"map":"maps/tournament desert/tournament desert.map","active_boundary":0},
            "skirmish":{"money":10000,"players":[{"player":1,"template":"FactionAmerica","start":1},{"player":2,"template":"FactionAmerica","start":2,"ai":true}]},
            "expect":[]
        });
        std::fs::write(&path, serde_json::to_vec(&fixture).unwrap()).unwrap();
        let expected = rgenerals_scenario::load_with_vfs(vfs, &path).unwrap();
        let (player, mut view) = super::prepare(vfs, &path, false).unwrap();
        assert_eq!(
            player.control_bar.infantry_light,
            [100.0, 100.0, 200.0, 200.0]
        );
        // Every color a player wears has a recolored ZHC layer, including the map
        // players' white, which is no MultiplayerColor.
        let bar = &player.control_bar;
        for c in bar
            .house_colors
            .values()
            .chain(bar.night_house_colors.values())
        {
            assert!(
                view.house_colors.contains(&c.map(|v| v as f32 / 255.0)),
                "{c:?}"
            );
        }
        assert!(view.house_colors.contains(&[1.0; 3]));
        assert!(
            view.static_models
                .iter()
                .any(|m| m.plan.batches.iter().any(|b| b.mapper.kind == 4))
        );
        std::fs::remove_file(path).unwrap();
        assert_eq!(
            expected.initial.core().checksum(),
            player.world.core().checksum()
        );
        assert!(
            view.static_models
                .iter()
                .any(|m| m.unit == "AmericaVehicleHumvee")
        );
        assert!(
            player
                .world
                .core()
                .team_system()
                .unwrap()
                .specs
                .iter()
                .any(|s| s.units.iter().any(|u| u.name == "AmericaInfantryRanger"))
        );
        let image = &player.control_bar.button_images["Command_ConstructAmericaPowerPlant"];
        assert!(
            view.art.regions.contains_key(image),
            "Power Plant uses its localized stock icon"
        );
        assert!(view.art.regions.contains_key("InGameUIAmericaBase"));
        let chem = &player.control_bar.button_images["Command_UpgradeAmericaChemicalSuits"];
        assert_eq!(chem, "SAChemsuit");
        assert_eq!(view.art.regions[chem].size, [60.0, 48.0]);
        assert_eq!(
            view.art.regions[&player.control_bar.upgrade_images["Upgrade_AmericaChemicalSuits"]]
                .size,
            [60.0, 48.0]
        );
        let cursors = crate::cursor::Bank::load(&player.control_bar, vfs).unwrap();
        assert!(
            cursors.contains("Arrow") && cursors.contains("AttackObj") && cursors.contains("Move")
        );
        let defender = player
            .templates
            .iter()
            .find(|t| t.name == "AmericaInfantryMissileDefender")
            .unwrap()
            .draw
            .as_ref()
            .unwrap();
        assert!(defender.primary_firing_only && defender.primary_finish_between);
        assert_eq!(defender.primary_mode.as_deref(), Some("ONCE"));
        let model = view
            .static_models
            .iter()
            .find(|m| m.unit == "AmericaInfantryMissileDefender")
            .unwrap();
        assert!(
            model.anim.as_ref().unwrap().clips.contains_key(
                &defender
                    .primary_animation
                    .as_ref()
                    .unwrap()
                    .to_ascii_lowercase()
            )
        );
        for (model_name, animation, compressed) in [
            ("AITECH_SKN", "aitech_skl.aitech_sta", true),
            ("ABARFRCCMD", "abarfrccmd.abarfrccmd", false),
        ] {
            let model = view
                .static_models
                .iter()
                .find(|m| m.model.name.eq_ignore_ascii_case(model_name))
                .unwrap();
            let loaded = &model.anim.as_ref().unwrap().clips[animation];
            assert_eq!(loaded.clip.flavor.is_some(), compressed);
            if !compressed {
                assert!(!loaded.clip.bit_channels.is_empty());
            }
            let unit = model.unit.split(":@").next().unwrap();
            let (_, binding) = player.model_states.iter().find(|(u, _)| u == unit).unwrap();
            assert!(
                binding.metrics.contains_key(animation),
                "{unit}: the live state machine owns the loaded clip"
            );
        }
        for o in player.world.core().objects() {
            if let Some(cash) = player.world.core().warehouse_cash(o.actor.id) {
                assert_eq!(
                    cash,
                    player
                        .world
                        .core()
                        .warehouse_boxes(o.actor.id)
                        .unwrap()
                        .max(0) as u64
                        * 75
                );
            }
        }
        let hidden = player
            .world
            .core()
            .objects()
            .find(|o| {
                player.world.core().warehouse_cash(o.actor.id).is_some()
                    && !crate::presentation::visible(&player, &view, o)
            })
            .expect("an unscouted warehouse")
            .actor
            .id;
        assert_eq!(
            crate::presentation::supply_cash(&player, &view, hidden),
            None,
            "fog conceals remaining supplies"
        );
        view.reveal = true;
        assert!(
            crate::presentation::supply_cash(&player, &view, hidden).is_some(),
            "spectating reveals supplies"
        );
        view.reveal = false;
        command_bar_builds_and_trains(player, view);
    }
    /// The stock OCL powers that fly in: the paratroopers descend and land and the
    /// planes leave; bombs and missiles do damage where they fall.
    fn aircraft_powers_deliver(mut player: crate::playback::Playback, center: u32) {
        use crate::input;
        use rgenerals_sim::objects::Message;
        let local = player.local.unwrap();
        let powers = [
            ("SCIENCE_Paradrop1", "SuperweaponParadropAmerica"),
            ("SCIENCE_DaisyCutter", "SuperweaponDaisyCutter"),
            (
                "SCIENCE_A10ThunderboltMissileStrike1",
                "SuperweaponA10ThunderboltMissileStrike",
            ),
        ];
        let at = player.world.core().object(center).unwrap().position;
        let target = [at[0] + 400.0, at[1] + 300.0, at[2]];
        // The bombs fall well away from the paratroopers, who would die (flung) there.
        let bombs = [at[0] + 400.0, at[1] - 100.0, at[2]];
        let start = player.world.core().objects().count();
        let rangers = |player: &crate::playback::Playback| {
            let core = player.world.core();
            core.objects()
                .filter(|o| {
                    o.actor.player == local
                        && core.templates()[o.template].name == "AmericaInfantryRanger"
                })
                .map(|o| (o.actor.id, o.position, core.contained_by(o.actor.id)))
                .collect::<Vec<_>>()
        };
        for (science, power) in powers {
            player.world.core_mut().add_science(local, science);
            input::send(
                &mut player,
                Message::DoSpecialPowerAtLocation {
                    power: power.into(),
                    position: if power.contains("Paradrop") {
                        target
                    } else {
                        bombs
                    },
                    angle: 0.0,
                    source: Some(center),
                },
            )
            .unwrap();
        }
        player.single_step();
        let created = player.world.core().objects().count() - start;
        assert!(created > 3, "the powers created their transports");
        let mut peak = 0.0_f32;
        let mut landings = std::collections::BTreeMap::new();
        for _ in 0..3000 {
            player.world.step(|_| {});
            for (id, position, inside) in rangers(&player) {
                peak = peak.max(position[2]);
                if inside.is_none() {
                    // ParachuteContain releases at landing; idle troops can then
                    // acquire enemies and move away during the rest of the test.
                    landings.entry(id).or_insert(position);
                }
            }
        }
        let landed = rangers(&player);
        let notes = player
            .world
            .core()
            .boundaries()
            .iter()
            .map(|b| b.note.as_ref())
            .collect::<std::collections::BTreeSet<_>>();
        eprintln!("{notes:?}");
        assert_eq!(landed.len(), 5, "{landed:?}");
        assert!(landed.iter().all(|(_, _, inside)| inside.is_none()));
        assert_eq!(landings.len(), 5, "{landings:?}");
        // ParachuteDirectly supplies an AI destination, not a landing radius:
        // ParachuteContain::onCollide(NULL) releases riders on ground contact.
        for p in landings.values() {
            let ground = player
                .world
                .core()
                .terrain()
                .unwrap()
                .sample(p[0], p[1])
                .unwrap()
                .height;
            assert!((p[2] - ground).abs() < 1.0);
        }
        assert!(peak > at[2] + 30.0, "they came down from the air");
        let core = player.world.core();
        assert!(
            !core
                .objects()
                .any(|o| core.templates()[o.template].name == "AmericaJetCargoPlane"),
            "the plane leaves the map"
        );
    }
    /// The player's whole path: select the Dozer, press its Power Plant button, place it;
    /// select the Command Center, train a Dozer from its button.
    fn command_bar_builds_and_trains(
        mut player: crate::playback::Playback,
        mut view: crate::terrain::View,
    ) {
        use crate::input;
        use rgenerals_sim::objects::Message;
        let local = player.local.unwrap();
        assert_eq!(local, 1);
        let first = |player: &crate::playback::Playback, kind: &str| {
            let core = player.world.core();
            core.objects()
                .find(|o| o.actor.player == local && core.templates()[o.template].is_kind_of(kind))
                .map(|o| o.actor.id)
                .unwrap()
        };
        let select = |player: &mut crate::playback::Playback, id| {
            input::send(player, Message::DestroySelectedGroup).unwrap();
            input::send(
                player,
                Message::CreateSelectedGroup {
                    new_group: true,
                    objects: vec![id],
                },
            )
            .unwrap();
            player.single_step();
        };
        let dozer = first(&player, "DOZER");
        select(&mut player, dozer);
        let slots = input::command_slots(&player);
        let plant = slots
            .iter()
            .find(|s| s.button.object.as_deref() == Some("AmericaPowerPlant"))
            .unwrap();
        assert_eq!(
            plant.availability,
            rgenerals_sim::command::Availability::Ready
        );
        assert!(plant.hotkey.is_some() && !plant.label.contains('&'));
        assert!(plant.cost.unwrap() > 0);
        // The stock layout: ControlBar.wnd's ButtonCommandNN rectangle presses the slot,
        // the radar looks, the bar background swallows clicks and the world keeps the rest.
        let bar = &player.control_bar;
        let button = bar
            .windows
            .iter()
            .find(|w| w.name == format!("ControlBar.wnd:ButtonCommand{:02}", plant.slot))
            .unwrap();
        let [x0, y0, x1, y1] = button.rect.map(|v| v as f32);
        let hit = |at| crate::scene::hit_test(&player, view.radar.as_ref(), false, at);
        assert_eq!(
            hit([(x0 + x1) / 2.0, (y0 + y1) / 2.0]),
            Some(crate::scene::Action::Slot(plant.slot))
        );
        assert!(matches!(
            hit([90.0, 520.0]),
            Some(crate::scene::Action::Look(_))
        ));
        assert_eq!(hit([700.0, 590.0]), Some(crate::scene::Action::Panel));
        assert_eq!(hit([400.0, 200.0]), None);
        // ReplayControl.wnd's invisible ButtonSlower (420,392)-(484,416) takes a replay's
        // left presses; the parent between the buttons does not.
        assert!(crate::scene::replay_button_hit(&player, [450.0, 400.0]));
        assert!(!crate::scene::replay_button_hit(&player, [500.0, 420.0]));
        // W3DRadar: the terrain image shades the map's tiles, the LeftHUD center looks at
        // the map center and stock RadarPriority puts units and structures on the radar.
        let radar = view.radar.as_ref().expect("radar terrain image");
        let texels: std::collections::BTreeSet<&[u8]> = radar.rgba.chunks(4).collect();
        assert!(texels.len() > 100, "{} radar colors", texels.len());
        assert!(view.art.regions.contains_key(crate::radar::IMAGE));
        let left = bar
            .windows
            .iter()
            .find(|w| w.name == "ControlBar.wnd:LeftHUD")
            .unwrap();
        let [lx0, ly0, lx1, ly1] = left.rect.map(|v| v as f32);
        let Some(crate::scene::Action::Look(center)) = hit([(lx0 + lx1) / 2.0, (ly0 + ly1) / 2.0])
        else {
            panic!("the radar center looks");
        };
        for i in 0..2 {
            assert!(
                (center[i] - radar.size[i] / 2.0).abs() <= radar.size[i] / 64.0,
                "{center:?} in {:?}",
                radar.size
            );
        }
        assert_eq!(bar.radar_priorities["AmericaVehicleDozer"], 3);
        assert_eq!(bar.radar_priorities["AmericaCommandCenter"], 2);
        assert_eq!(bar.radar_water, Some([140, 140, 255]));
        // PopulateInGameDiplomacyPopup: a row per occupied slot, the AI named by its
        // difficulty with no lobby team, both sides alive.
        let rows = crate::scene::diplomacy_rows(&player);
        let shown: Vec<_> = rows
            .iter()
            .map(|r| {
                (
                    r.name.as_str(),
                    r.side.as_str(),
                    r.team.as_str(),
                    r.status.as_str(),
                )
            })
            .collect();
        assert_eq!(
            shown,
            vec![
                ("player0", "USA", "None", "Playing"),
                ("Medium Army", "USA", "CPU", "Playing")
            ]
        );
        // Recolor_Asset: HOUSECOLOR meshes take each resolved lobby slot's color.
        assert!(
            view.static_models
                .iter()
                .any(|m| m.plan.batches.iter().any(|b| b.house))
        );
        // Player::initFromDict: the map's players keep their own colors (the neutral
        // player white); the lobby slots' colors replace theirs.
        let neutral = player.world.core().players().unwrap().players[0].id;
        assert_eq!(player.control_bar.house_colors[&neutral], [255; 3]);
        for owner in [1, 2] {
            let color = player.control_bar.house_colors[&owner].map(|v| v as f32 / 255.0);
            assert_eq!(crate::presentation::house(&player, owner), color);
        }
        // W3DView::init with GameData's camera: the start looks north from the south
        // base toward the enemy, centered on the local Command Center.
        assert!(view.stock_camera.is_some(), "{:?}", bar.camera);
        let center = first(&player, "COMMANDCENTER");
        let at = player.world.core().object(center).unwrap().position;
        let screen = view.camera.project([at[0], at[2], at[1]]).unwrap();
        assert!((screen[0] - 400.0).abs() < 1.0 && (screen[1] - 300.0).abs() < 1.0);
        let ahead = view.camera.project([at[0], at[2], at[1] + 200.0]).unwrap();
        assert!(ahead[1] < screen[1], "the enemy side (+y) is up the screen");
        assert_eq!(bar.sides["FactionAmerica"], "America");
        for image in [
            "InGameUIAmericaBase",
            "SALogo",
            "PowerBarSlider",
            "Cameo_hilited",
        ] {
            assert!(view.art.regions.contains_key(image), "{image} packed");
        }
        let dozer_portrait = &bar.portraits["AmericaVehicleDozer"];
        assert!(view.art.regions.contains_key(dozer_portrait));
        assert!(bar.descriptions.contains_key(&plant.button.name));
        assert_eq!(bar.borders[&plant.button.name], "BUILD");
        // ButtonLarge toggles CONTROL_BAR_STAGE_LOW: ControlBarParent moves down to 90%
        // of the screen with every bar window, so the button follows and the command
        // button's old rectangle becomes world.
        let hit = |player: &crate::playback::Playback, at| {
            crate::scene::hit_test(player, view.radar.as_ref(), false, at)
        };
        let toggle = (0..160)
            .flat_map(|x| (0..120).map(move |y| [x as f32 * 5.0, y as f32 * 5.0]))
            .find(|&at| hit(&player, at) == Some(crate::scene::Action::ToggleBar))
            .expect("ButtonLarge");
        player.bar_low = true;
        let offset = crate::scene::bar_offset(&player);
        assert!(offset > 50.0, "{offset}");
        assert_eq!(hit(&player, toggle), None);
        assert_eq!(
            hit(&player, [toggle[0], toggle[1] + offset]),
            Some(crate::scene::Action::ToggleBar)
        );
        assert_eq!(hit(&player, [(x0 + x1) / 2.0, (y0 + y1) / 2.0]), None);
        player.bar_low = false;
        let (_, mode) = input::press_slot(&mut player, plant);
        let Some(input::Mode::Place {
            unit,
            builder,
            angle,
            ..
        }) = mode
        else {
            panic!("the Power Plant button arms a placement");
        };
        // placeBuildAvailable: it starts at the template's PlacementViewAngle.
        assert_ne!(angle, 0.0);
        assert_eq!(
            Some(&angle),
            player.control_bar.placement_angles.get("AmericaPowerPlant")
        );
        // Beside the Dozer: legal, and it is what the construct message will accept.
        let core = player.world.core();
        let at = core.object(builder).unwrap().position;
        let spot = (0..40)
            .flat_map(|i| [[i as f32 * 10.0, 80.0], [80.0, i as f32 * 10.0]])
            .map(|[x, y]| [at[0] + x, at[1] + y, at[2]])
            .find(|&p| core.placement_legal(builder, &unit, p, 0.0))
            .expect("a legal Power Plant spot near the Dozer");
        input::send(
            &mut player,
            Message::DozerConstruct {
                unit,
                position: spot,
                angle: 0.0,
            },
        )
        .unwrap();
        player.single_step();
        let report = player.world.core().construction_report().unwrap();
        assert!(report.sites.values().any(|s| s.under_construction));
        let site = *report
            .sites
            .iter()
            .find(|(_, s)| s.under_construction)
            .unwrap()
            .0;
        let scaffold = view
            .static_models
            .iter()
            .position(|m| m.unit == "AmericaPowerPlant:SCAFFOLD")
            .expect("stock scaffold loaded");
        view.update_fog(&player);
        let (_, instances) = view.instances(&player, None);
        let scaffold_y = |instances: &[crate::terrain::Instance]| {
            instances
                .iter()
                .find(|i| {
                    i.position[0] == spot[0]
                        && i.position[2] == spot[1]
                        && i.position[1] > -10_000.0
                })
                .map(|i| i.position[1])
        };
        assert_eq!(
            scaffold_y(&instances[scaffold]),
            None,
            "the scaffold remains hidden while the site awaits its builder"
        );
        let step = |player: &mut crate::playback::Playback| {
            player.world.step(|_| {});
            let inputs = crate::draw_state::Inputs::new(&player.world, player.local, &player.sway);
            for (_, binding) in &mut player.model_states {
                binding.step(&player.world, &inputs);
            }
        };
        // A placement ghost of an animated template that already has actors still
        // gets its own pose region, so it draws.
        view.update_actor_poses(&player).unwrap();
        let ghost = crate::terrain::Ghost {
            unit: "AmericaPowerPlant",
            position: spot,
            angle: 0.0,
            legal: true,
        };
        let (_, instances) = view.instances(&player, Some(&ghost));
        let frame = view.frame(&player, &[], &instances);
        let plant = view
            .static_models
            .iter()
            .position(|m| m.unit == "AmericaPowerPlant")
            .unwrap();
        assert!(
            view.static_models[plant].anim.is_some(),
            "the Power Plant animates"
        );
        let regions = frame.extra_vertices[plant].map_or(usize::MAX, |v| {
            v.len() / view.static_models[plant].plan.vertices.len()
        });
        assert!(instances[plant].len() >= 2 && regions >= instances[plant].len());
        let checksum = player.world.core().checksum();
        let mut hud = crate::scene::Hud::idle(&player);
        hud.view = Some(&view);
        crate::scene::draw(&hud);
        assert_eq!(
            player.world.core().checksum(),
            checksum,
            "render preparation is read-only"
        );
        let body_y = |view: &crate::terrain::View, player: &crate::playback::Playback| {
            let (_, instances) = view.instances(player, None);
            view.static_models
                .iter()
                .zip(&instances)
                .filter(|(m, _)| {
                    m.unit == "AmericaPowerPlant" || m.unit.starts_with("AmericaPowerPlant:@")
                })
                .flat_map(|(_, instances)| instances)
                .find(|i| {
                    i.position[0] == spot[0]
                        && i.position[2] == spot[1]
                        && i.position[1] > -10_000.0
                })
                .expect("construction body drawn")
                .position[1]
        };
        for _ in 0..300 {
            if player.world.core().construction_report().unwrap().sites[&site].partial {
                break;
            }
            step(&mut player);
        }
        let initial_height = body_y(&view, &player);
        for _ in 0..250 {
            step(&mut player);
        }
        assert!(
            body_y(&view, &player) > initial_height,
            "the building rises inside the stationary scaffold"
        );
        assert_eq!(
            scaffold_y(&view.instances(&player, None).1[scaffold]),
            Some(crate::terrain::FOOT + spot[2])
        );
        // Stop the Dozer, then right click the unfinished building on screen to resume.
        let percent = |player: &crate::playback::Playback| {
            player.world.core().construction_report().unwrap().sites[&site].percent
        };
        input::send(&mut player, Message::DestroySelectedGroup).unwrap();
        input::send(
            &mut player,
            Message::CreateSelectedGroup {
                new_group: true,
                objects: vec![builder],
            },
        )
        .unwrap();
        input::send(&mut player, Message::DoStop).unwrap();
        for _ in 0..30 {
            step(&mut player);
        }
        let stopped = percent(&player);
        for _ in 0..30 {
            step(&mut player);
        }
        assert_eq!(percent(&player), stopped, "a stopped Dozer stops building");
        // Walk it away so it does not stand between the camera and the site.
        input::send(
            &mut player,
            Message::DoMoveTo {
                position: [spot[0] + 150.0, spot[1] - 150.0, spot[2]],
            },
        )
        .unwrap();
        for _ in 0..150 {
            step(&mut player);
        }
        view.camera.set_look_at([spot[0], spot[1]]);
        // Look south at it, so the Command Center south of the site is behind it.
        view.camera
            .set_angle(view.camera.angle() + std::f32::consts::PI);
        view.update_fog(&player);
        let height = player.world.core().object_height(site).unwrap();
        let geometry = player
            .world
            .core()
            .partition()
            .unwrap()
            .entry(site)
            .unwrap()
            .geometry;
        let (major, minor) = (geometry.major, geometry.minor);
        let points = [
            [0.0, 0.0, 0.0],
            [0.0, 0.0, height * 0.9],
            [major * 0.9, minor * 0.9, 0.0],
            [-major * 0.9, -minor * 0.9, 0.0],
            [major * 0.9, -minor * 0.9, height * 0.5],
            [-major * 0.9, minor * 0.9, height * 0.5],
        ];
        for [dx, dy, dz] in points {
            let at = view
                .camera
                .project([spot[0] + dx, spot[2] + dz, spot[1] + dy])
                .unwrap();
            assert_eq!(
                input::pick(&view, &player, at),
                Some(input::Pick::Actor(site)),
                "clicking the site at offset {dx} {dy} {dz} ({major} x {minor} x {height})"
            );
        }
        let resume = input::context_message(&player, Some(input::Pick::Actor(site)));
        assert_eq!(resume, Some(Message::ResumeConstruction { target: site }));
        input::send(&mut player, resume.unwrap()).unwrap();
        for _ in 0..150 {
            step(&mut player);
        }
        assert!(
            percent(&player) > stopped,
            "the Dozer resumes the stopped building"
        );
        // Complete through the shared command path, without changing the scenario's limit.
        for _ in 0..750 {
            step(&mut player);
        }
        assert!(
            !player.world.core().construction_report().unwrap().sites[&site].under_construction
        );
        view.update_fog(&player);
        assert!(
            scaffold_y(&view.instances(&player, None).1[scaffold]).is_none(),
            "completion removes scaffolding"
        );
        player.restart();
        view.update_fog(&player);
        assert!(
            view.instances(&player, None).1[scaffold].is_empty(),
            "restart removes the site and scaffold"
        );
        // Reapply the original selection for the following command-bar checks.

        // Right click on the ground moves a unit; the bar shows what the producer offers.
        let center = first(&player, "COMMANDCENTER");
        select(&mut player, center);
        let slots = input::command_slots(&player);
        let train = slots
            .iter()
            .find(|s| s.button.object.as_deref() == Some("AmericaVehicleDozer"))
            .unwrap();
        let (message, _) = input::press_slot(&mut player, train);
        input::send(&mut player, message.unwrap()).unwrap();
        player.single_step();
        let rows = input::queue_rows(&player);
        assert_eq!(rows.len(), 1);
        input::send(&mut player, rows[0].cancel.clone()).unwrap();
        player.single_step();
        assert!(input::queue_rows(&player).is_empty());
        // Promotions: rank one's point buys the Spy Drone science, whose button appears.
        let core = player.world.core();
        assert_eq!(core.rank_of(local).unwrap().purchase_points, 1);
        let drone = |player: &crate::playback::Playback| {
            input::command_slots(player)
                .into_iter()
                .find(|s| s.button.special_power.as_deref() == Some("SpecialPowerSpyDrone"))
        };
        assert!(drone(&player).is_none());
        let shortcut = |player: &crate::playback::Playback| {
            input::shortcut_slots(player)
                .into_iter()
                .find(|s| s.slot.button.special_power.as_deref() == Some("SpecialPowerSpyDrone"))
        };
        // The Command Center's science-free Spy Satellite Scan is on the bar from the start.
        let names = |player: &crate::playback::Playback| {
            input::shortcut_slots(player)
                .into_iter()
                .map(|s| (s.window.clone(), s.slot.button.name))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            names(&player),
            [(
                "GenPowersShortcutBarUS.wnd:ButtonCommand1".to_owned(),
                "Command_SpySatelliteScanFromShortcut".to_owned()
            )]
        );
        let slots = input::purchase_slots(&player);
        // Rank 8 shows Daisy Cutter, Leaflet Drop and Spectre; the SCRIPT_ONLY MOAB
        // placeholder in slot 4 stays hidden.
        let rank8: Vec<_> = slots
            .iter()
            .filter(|(w, _)| w.contains("ButtonRank8"))
            .map(|(_, s)| s.button.name.as_str())
            .collect();
        assert_eq!(
            rank8,
            [
                "Command_PurchaseScienceDaisyCutter",
                "Command_PurchaseScienceLeafletDrop",
                "Command_PurchaseScienceSpectreGunship"
            ]
        );
        let (_, buy) = slots
            .iter()
            .find(|(_, s)| s.button.sciences.iter().any(|n| n == "SCIENCE_SpyDrone"))
            .unwrap();
        // The promotion's tooltip names and describes the science it buys.
        let tip = crate::scene::slot_tooltip(&player, buy, true);
        let (name, description) = &player.control_bar.sciences["SCIENCE_SpyDrone"];
        assert!(!description.is_empty() && !name.is_empty());
        assert_eq!((&tip.name, &tip.description), (name, description));
        let message = input::purchase_message(&player, buy).unwrap();
        input::send(&mut player, message).unwrap();
        player.single_step();
        let button = drone(&player).expect("the bought power shows on the Command Center");
        assert_eq!(
            button.availability,
            rgenerals_sim::command::Availability::Ready
        );
        let side = shortcut(&player).expect("and on the side bar's first button");
        assert_eq!(side.window, "GenPowersShortcutBarUS.wnd:ButtonCommand1");
        assert_eq!(
            names(&player)[1].0,
            "GenPowersShortcutBarUS.wnd:ButtonCommand2"
        );
        assert_eq!(side.source, center);
        assert_eq!(
            side.slot.availability,
            rgenerals_sim::command::Availability::Ready
        );
        assert!(
            player
                .control_bar
                .windows
                .iter()
                .any(|w| w.name == side.parent && w.image() == Some("SATraySmall"))
        );
        let (_, side_mode) = input::press_shortcut(&player, &side);
        assert!(
            matches!(side_mode, Some(input::Mode::Power { source, .. }) if source == center),
            "the shortcut arms the power from the Command Center"
        );
        let (message, mode) = input::press_slot(&mut player, &button);
        assert!(message.is_none());
        let mode = mode.unwrap();
        // The armed power shows SpyDroneRadiusCursor at its RadiusCursorRadius.
        let (decal, radius, owner) = input::radius_cursor(&player, &mode).unwrap();
        assert_eq!(radius, 250.0);
        assert_eq!(Some(owner), player.local);
        assert_eq!(decal.texture, "sccspydrone_usa.tga");
        assert_eq!((decal.opacity, decal.throb), ([0.5, 1.0], 30));
        assert_eq!(decal.color, Some([240, 240, 240]));
        assert!(
            player
                .control_bar
                .radius_cursors
                .contains_key("ARTILLERYBARRAGE")
        );
        let at = player.world.core().object(center).unwrap().position;
        let count = player.world.core().objects().count();
        let message = input::mode_message(
            &player,
            &mode,
            Some(input::Pick::Ground([at[0] + 100.0, at[1], at[2]])),
        )
        .unwrap();
        input::send(&mut player, message).unwrap();
        player.single_step();
        assert_eq!(player.world.core().objects().count(), count + 1);
        assert_eq!(
            drone(&player).unwrap().availability,
            rgenerals_sim::command::Availability::NotReady
        );
        let side = shortcut(&player).unwrap();
        assert_eq!(
            side.slot.availability,
            rgenerals_sim::command::Availability::NotReady
        );
        assert!(side.percent.is_some_and(|p| p < 1.0), "{:?}", side.percent);
        aircraft_powers_deliver(player, center);
    }

    /// Local integration with source-derived CommandXlat: a click on the enemy barracks
    /// under the firing Particle Cannon beam is MSG_DO_SPECIAL_POWER_OVERRIDE_DESTINATION
    /// at the terrain point under the cursor (`screenToTerrain`), so the beam can be
    /// steered across the building; the hover hint evaluates at the barracks itself.
    #[test]
    fn particle_beam_click_over_a_building_drives_to_the_cursor() {
        use rgenerals_sim::objects::Message;
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let setup = |id: u32, player: u32, unit: &str, at: [f32; 3]| {
            serde_json::json!({"id": id, "player": player, "unit": unit, "position": at,
                "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}})
        };
        let scenario = serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 8000, "map_objects": true,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "skirmish": {"money": 0, "players": [
                {"player": 1, "template": "FactionAmerica", "start": 1},
                {"player": 2, "template": "FactionAmerica", "start": 2}]},
            "objects": [
                setup(900, 1, "AmericaParticleCannonUplink", [800.0, 1000.0, 40.0]),
                setup(901, 1, "AmericaPowerPlant", [800.0, 1300.0, 40.0]),
                setup(902, 1, "AmericaPowerPlant", [800.0, 700.0, 40.0]),
                setup(903, 2, "AmericaBarracks", [1400.0, 1000.0, 40.0]),
            ],
            "messages": [
                {"tick": 7300, "player": 1, "message": {"type": "create_selected_group", "new_group": true, "objects": [900]}},
                {"tick": 7300, "player": 1, "message": {"type": "do_special_power_at_location", "power": "SuperweaponParticleUplinkCannon", "position": [1400.0, 1000.0, 40.0], "angle": 0.0, "source": 900}},
            ],
        });
        let (mut player, _view) = super::prepare_value(vfs, scenario, "beam", false).unwrap();
        player.local = Some(1);
        for _ in 0..7400 {
            player.single_step();
        }
        let barracks = Some(crate::input::Pick::Actor(903));
        let power = "SuperweaponParticleUplinkCannon".to_string();
        let drive = |position: [f32; 3]| Message::DoSpecialPowerOverrideDestination {
            power: power.clone(),
            position,
            source: Some(900),
        };
        let context = crate::input::context(&player, barracks).unwrap();
        assert_eq!(context.hint, crate::input::Hint::OverrideDestination);
        assert_eq!(context.message, Some(drive([1400.0, 1000.0, 40.0])));
        assert!(crate::input::click_commands(&player, 903, false));
        let edge = [1420.0, 1015.0, 40.0];
        assert_eq!(
            crate::input::click_message(&player, barracks, Some(edge)),
            Some(drive(edge))
        );
    }

    /// Local integration with source-derived CommandXlat evaluateContextCommand: an
    /// enemy out of a Ranger's range is MSG_DO_ATTACK_OBJECT_AFTER_MOVING_HINT (the
    /// OutRange cursor), while an unarmed supply truck has no attack on it and only a move
    /// hint, which a click does not send onto the object.
    #[test]
    fn stock_context_hints_for_attacks_out_of_range_and_unarmed() {
        use rgenerals_sim::objects::Message;
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let setup = |id: u32, player: u32, unit: &str, at: [f32; 3]| {
            serde_json::json!({"id": id, "player": player, "unit": unit, "position": at,
                "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}})
        };
        let scenario = serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 600, "map_objects": true,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "skirmish": {"money": 10000, "players": [
                {"player": 1, "template": "FactionAmerica", "start": 1},
                {"player": 2, "template": "FactionAmerica", "start": 2}]},
            "objects": [
                setup(900, 1, "AmericaInfantryRanger", [1200.0, 700.0, 40.0]),
                setup(901, 2, "AmericaVehicleHumvee", [1500.0, 700.0, 40.0]),
                setup(902, 1, "ChinaVehicleSupplyTruck", [1200.0, 800.0, 40.0]),
            ],
            "messages": [],
        });
        let (mut player, _view) = super::prepare_value(vfs, scenario, "hints", false).unwrap();
        player.local = Some(1);
        player.single_step();
        let humvee = Some(crate::input::Pick::Actor(901));
        let select = |player: &mut crate::playback::Playback, id: u32| {
            let message = Message::CreateSelectedGroup {
                new_group: true,
                objects: vec![id],
            };
            crate::input::send(player, message).unwrap();
            player.single_step();
        };
        select(&mut player, 900);
        let context = crate::input::context(&player, humvee).unwrap();
        assert_eq!(context.hint, crate::input::Hint::AttackAfterMoving);
        assert_eq!(
            context.message,
            Some(Message::DoAttackObject { target: 901 })
        );
        let mode = crate::input::Mode::Normal;
        assert_eq!(
            crate::cursor::name(&player, &mode, humvee, false, false),
            "OutRange"
        );
        select(&mut player, 902);
        let context = crate::input::context(&player, humvee).unwrap();
        assert_eq!(
            (context.hint, context.message),
            (crate::input::Hint::MoveTo, None)
        );
        assert_eq!(
            crate::cursor::name(&player, &mode, humvee, false, false),
            "Move"
        );
        // Placing a structure hides the pointer over the ground (no Build resource).
        let place = crate::input::Mode::Place {
            unit: "AmericaPowerPlant".into(),
            builder: 902,
            angle: 0.0,
            anchor: None,
            power: None,
        };
        let ground = Some(crate::input::Pick::Ground([1300.0, 900.0, 40.0]));
        assert_eq!(
            crate::cursor::name(&player, &place, ground, false, false),
            "Build"
        );
    }
    /// Local integration with source-derived CommandXlat: a right click on a salvage
    /// crate with a SALVAGER selected is MSG_DO_SALVAGE (canSelectionSalvage), which
    /// voices VoiceSalvage and moves the Technical onto the crate as MSG_DO_MOVETO.
    #[test]
    fn stock_technical_salvages_a_crate() {
        use rgenerals_sim::objects::Message;
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let setup = |id: u32, player: u32, unit: &str, at: [f32; 3]| {
            serde_json::json!({"id": id, "player": player, "unit": unit, "position": at,
                "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}})
        };
        let scenario = serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 600, "map_objects": true,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "skirmish": {"money": 10000, "players": [
                {"player": 1, "template": "FactionGLA", "start": 1},
                {"player": 2, "template": "FactionAmerica", "start": 2}]},
            "objects": [
                setup(900, 1, "GLAVehicleTechnical", [1200.0, 700.0, 0.0]),
                setup(901, 2, "SalvageCrate", [1300.0, 700.0, 40.0]),
            ],
            "messages": [],
        });
        let (mut player, _view) = super::prepare_value(vfs, scenario, "salvage", false).unwrap();
        player.local = Some(1);
        player.single_step();
        let select = Message::CreateSelectedGroup {
            new_group: true,
            objects: vec![900],
        };
        crate::input::send(&mut player, select).unwrap();
        player.single_step();
        let message =
            crate::input::context_message(&player, Some(crate::input::Pick::Actor(901))).unwrap();
        assert!(matches!(message, Message::DoSalvage { .. }), "{message:?}");
        crate::input::send(&mut player, message).unwrap();
        while player.world.tick() < 300 && player.world.core().object(901).is_some() {
            player.single_step();
        }
        assert!(player.world.core().object(901).is_none(), "picked up");
    }
    /// Local integration with source-derived W3DScienceModelDraw: the SalvageCrate
    /// draws only for an active local player with SCIENCE_GLA (the GLA's intrinsic
    /// science). An American player does not see it, even one owning it.
    #[test]
    fn stock_salvage_crates_show_only_to_gla_players() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let scenario = serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 30, "map_objects": true,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "skirmish": {"money": 10000, "players": [
                {"player": 1, "template": "FactionGLA", "start": 1},
                {"player": 2, "template": "FactionAmerica", "start": 2}]},
            "objects": [{"id": 900, "player": 2, "unit": "SalvageCrate", "position": [1300.0, 700.0, 0.0],
                "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}}],
            "messages": [],
        });
        let (mut player, view) = super::prepare_value(vfs, scenario, "salvage", false).unwrap();
        player.single_step();
        let template = player.world.core().object(900).unwrap().template;
        assert_eq!(
            player.templates[template]
                .draw
                .as_ref()
                .and_then(|d| d.required_science.as_deref()),
            Some("SCIENCE_GLA")
        );
        let core = player.world.core();
        assert!(core.has_science(1, "SCIENCE_GLA") && !core.has_science(2, "SCIENCE_GLA"));
        player.local = Some(2);
        let o = player.world.core().object(900).unwrap();
        assert!(!crate::presentation::visible(&player, &view, o));
        player.local = None;
        let o = player.world.core().object(900).unwrap();
        assert!(
            crate::presentation::visible(&player, &view, o),
            "no local player"
        );
    }

    /// Local integration with source-derived W3DPoliceCarDraw: the police car's
    /// CVPoliceCar clip is held at m_curFrame, which advances a quarter frame per draw
    /// and wraps. A dynamic light eight units above the car follows its colors over
    /// a 3..20 far attenuation range and fades over five frames once the car is gone.
    #[test]
    fn stock_police_car_flashes_its_light() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 300,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [{"id": 1, "player": 1, "unit": "PoliceCar", "position": [500.0, 500.0, 0.0],
                "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}}],
            "messages": [],
            "construction": {"players": [{"player": 1, "money": 0}], "shroud_disabled": true}
        })).unwrap();
        let catalog = rgenerals_assets::data::Catalog::load(vfs).unwrap();
        let lib = std::sync::Arc::new(crate::particles::Library::load(
            &catalog,
            &prepared.templates,
            vfs,
        ));
        let mut player = crate::playback::Playback::new(prepared, false);
        player.particles = Some(crate::particles::Particles::new(lib));
        let map = rgenerals_assets::map::load(vfs, "maps/tournament desert/tournament desert.map")
            .unwrap();
        let mut view = crate::terrain::View::new(map, None);
        let model = rgenerals_assets::w3d::load(vfs, "art/w3d/cvpolicecar.w3d").unwrap();
        let plan = crate::model::prepare(&model);
        view.static_models.push(crate::terrain::StaticModel {
            unit: "PoliceCar".into(),
            model,
            plan,
            anim: None,
        });
        super::attach_model_states(vfs, &mut player, &mut view);
        let mut last: Option<f32> = None;
        let mut wrapped = false;
        for _ in 0..200 {
            player.single_step();
            let binding = player.binding("PoliceCar").unwrap();
            let track = &binding.tracks[0];
            let (frame, color) = track.police.unwrap();
            assert_eq!(track.frame, frame);
            assert_eq!(color, crate::draw_state::police_color(frame));
            if let Some(l) = last {
                if frame < l {
                    wrapped = true;
                    assert_eq!(frame, 0.0);
                } else {
                    assert!((frame - l - 0.25).abs() < 1e-5);
                }
            }
            last = Some(frame);
            let lights = &player.particles.as_ref().unwrap().lights.list;
            let p = player.world.core().object(1).unwrap().position;
            let light = lights
                .iter()
                .find(|l| l.position == [p[0], p[1], p[2] + 8.0])
                .expect("the police light");
            assert_eq!((light.start, light.end, light.color), (3.0, 20.0, color));
        }
        assert!(wrapped, "the clip wraps");
        assert_eq!(crate::draw_state::police_color(10.0), [0.0, 0.0, 1.0]);
        assert_eq!(crate::draw_state::police_color(4.0), [1.0, 0.0, 0.0]);
    }
    /// Local integration with source-derived W3DModelDraw::adjustTransformMtx: the
    /// Technical's gunner module (AttachToBoneInAnotherModule = Dum_Turret) draws at
    /// the truck's pristine Dum_Turret bone, runs its own condition states (20Cal
    /// shown, FIRING_A while shooting) and its muzzle bone carries the offset.
    #[test]
    fn stock_technical_gunner_module_attaches_to_the_turret_bone() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id, player, unit, x| {
            serde_json::json!({"id": id, "player": player, "unit": unit, "position": [x, 500.0, 0.0],
            "module_tags": null, "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}})
        };
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 300,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [object(1, 1, "GLAVehicleTechnicalChassisOne", 500.0),
                object(2, 2, "AmericaInfantryRanger", 600.0)],
            "messages": [
                {"tick": 0, "player": 1, "message": {"type": "create_selected_group", "new_group": true, "objects": [1]}},
                {"tick": 1, "player": 1, "message": {"type": "do_attack_object", "target": 2}}],
            "construction": {"players": [{"player": 1, "money": 0}, {"player": 2, "money": 0}],
                "shroud_disabled": true}
        })).unwrap();
        let unit = "GLAVehicleTechnicalChassisOne";
        let gun = &prepared.control_bar.additional_draws[unit][0];
        assert_eq!(gun.attach_to_bone.as_deref(), Some("dum_turret"));
        assert!(gun.model.eq_ignore_ascii_case("UITech_SKN"));
        let mut player = crate::playback::Playback::new(prepared, false);
        let map = rgenerals_assets::map::load(vfs, "maps/tournament desert/tournament desert.map")
            .unwrap();
        let mut view = crate::terrain::View::new(map, None);
        let truck = rgenerals_assets::w3d::load(vfs, "art/w3d/uvtechtrck.w3d").unwrap();
        let plan = crate::model::prepare(&truck);
        view.static_models.push(crate::terrain::StaticModel {
            unit: unit.into(),
            model: truck,
            plan,
            anim: None,
        });
        super::load_auxiliary_models(vfs, &player, &mut view).unwrap();
        super::attach_model_states(vfs, &mut player, &mut view);
        let bone = rgenerals_assets::w3d::pristine_bones(vfs, "art/w3d/uvtechtrck.w3d")
            .unwrap()
            .into_iter()
            .find(|(n, _)| n == "dum_turret")
            .unwrap()
            .1;
        assert!(bone[2] > 0.0, "{bone:?}");
        let key = format!("{unit}:DRAW0");
        assert_eq!(player.binding(&key).unwrap().attach_offset, Some(bone));
        let mut fired = false;
        for _ in 0..300 {
            player.single_step();
            let binding = player.binding(&key).unwrap();
            let track = binding.tracks.iter().find(|t| t.id == 1).unwrap();
            let state = binding.state(track).unwrap();
            assert!(state.model.eq_ignore_ascii_case("UITech_SKN"));
            let model = &view
                .static_models
                .iter()
                .find(|m| m.unit == key)
                .unwrap()
                .model;
            let hidden = crate::terrain::hidden_meshes(model, track.visibility());
            for (mesh, hidden) in model.meshes.iter().zip(&hidden) {
                let name = mesh.name.to_ascii_uppercase();
                if name.ends_with("50CAL") || name.ends_with("RPG") {
                    assert!(*hidden, "{}", mesh.name);
                } else if name.ends_with("20CAL") {
                    assert!(!*hidden, "{}", mesh.name);
                }
            }
            fired |= player.world.core().object(1).unwrap().actor.shots > 0
                && state.flags.iter().flatten().any(|f| f == "FIRING_A");
            if fired {
                break;
            }
        }
        assert!(fired, "the gunner's FIRING_A state plays while shooting");
    }
    /// Local integration with source-derived W3DDebrisDraw: a dead Technical throws its
    /// gunner (OCL_TechnicalAirDeathStart), who plays one AnimationSet's INITIAL clip
    /// once, loops FLYING and plays FINAL with FX_TechnicalGunnerHitsGround once he has
    /// landed.
    #[test]
    fn stock_technical_gunner_debris_plays_its_animation_set() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id, player, unit, x| {
            serde_json::json!({"id": id, "player": player, "unit": unit, "position": [x, 500.0, 0.0],
            "module_tags": null, "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}})
        };
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 600,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [object(1, 1, "GLAVehicleTechnicalChassisOne", 500.0),
                object(2, 2, "AmericaTankCrusader", 620.0)],
            "messages": [
                {"tick": 0, "player": 2, "message": {"type": "create_selected_group", "new_group": true, "objects": [2]}},
                {"tick": 1, "player": 2, "message": {"type": "do_attack_object", "target": 1}}],
            "construction": {"players": [{"player": 1, "money": 0}, {"player": 2, "money": 0}],
                "shroud_disabled": true}
        })).unwrap();
        let mut player = crate::playback::Playback::new(prepared, false);
        player.world.core_mut().set_initial_health(1, 1).unwrap();
        let map = rgenerals_assets::map::load(vfs, "maps/tournament desert/tournament desert.map")
            .unwrap();
        let mut view = crate::terrain::View::new(map, None);
        let unit = "GenericDebris:UITech_Man_SKN";
        let model = rgenerals_assets::w3d::load(vfs, "art/w3d/uitech_man_skn.w3d").unwrap();
        let plan = crate::model::prepare(&model);
        view.static_models.push(crate::terrain::StaticModel {
            unit: unit.into(),
            model,
            plan,
            anim: None,
        });
        super::attach_model_states(vfs, &mut player, &mut view);
        assert!(view.static_models[0].anim.is_some(), "the clips load");
        let mut gunner = None;
        let mut clips: Vec<String> = vec![];
        let mut fx = vec![];
        for _ in 0..600 {
            player.single_step();
            let binding = player.binding(unit).unwrap();
            assert!(binding.debris.is_some());
            let Some(track) = binding
                .tracks
                .iter()
                .find(|t| gunner.is_none_or(|g| g == t.id))
            else {
                continue;
            };
            gunner = Some(track.id);
            if let Some(f) = &track.debris_fx {
                assert!(!player.world.core().above_terrain(track.id));
                fx.push((f.clone(), clips.len()));
            }
            let clip = binding.state(track).unwrap().animations[0].name.clone();
            if clips.last() != Some(&clip) {
                clips.push(clip);
            }
            if player.world.core().object(track.id).is_none() {
                break;
            }
        }
        assert!(gunner.is_some(), "the Technical died and threw its gunner");
        assert_eq!(clips.len(), 3, "{clips:?}");
        let set = &clips[0][..clips[0].len() - 1];
        for (k, clip) in clips.iter().enumerate() {
            assert_eq!(*clip, format!("{set}{}", k + 1), "{clips:?}");
        }
        // FXFinal plays on the frame FINAL starts, after INITIAL and FLYING.
        assert_eq!(fx, [("FX_TechnicalGunnerHitsGround".to_string(), 2)]);
    }

    /// Local integration of NeutronMissileSlowDeathBehavior::doScorchBlast: each
    /// blast's ScorchDelay after activation sets BURNED on everything within its outer
    /// radius, so the tree 40 away turns to its burned PTDogwod01_B model with the
    /// first (60) blast, the Crusader 100 away with the third (120), and the one 300
    /// away, beyond the widest (210), stays unburned.
    #[test]
    fn stock_neutron_blasts_burn_what_they_reach() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id, unit, x| {
            serde_json::json!({"id": id, "player": 2, "unit": unit, "position": [x, 600.0, 0.0],
            "module_tags": null, "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}})
        };
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 60,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [object(1, "BaikonurRocketDetonation", 600.0),
                object(2, "GenericTree", 640.0),
                object(3, "AmericaTankCrusader", 700.0),
                object(4, "AmericaTankCrusader", 900.0)],
            "messages": [],
            "construction": {"players": [{"player": 2, "money": 0}], "shroud_disabled": true}
        })).unwrap();
        let mut player = crate::playback::Playback::new(prepared, false);
        let map = rgenerals_assets::map::load(vfs, "maps/tournament desert/tournament desert.map")
            .unwrap();
        let mut view = crate::terrain::View::new(map, None);
        let model = rgenerals_assets::w3d::load(vfs, "art/w3d/ptdogwod01.w3d").unwrap();
        let plan = crate::model::prepare(&model);
        view.static_models.push(crate::terrain::StaticModel {
            unit: "GenericTree".into(),
            model,
            plan,
            anim: None,
        });
        super::attach_model_states(vfs, &mut player, &mut view);
        let mut burned = [None; 5];
        for _ in 0..60 {
            player.single_step();
            let core = player.world.core();
            for (id, at) in burned.iter_mut().enumerate().skip(2) {
                if at.is_none() && core.module_flags(id as u32).contains(&"BURNED") {
                    *at = Some(core.tick());
                }
            }
        }
        let [_, _, Some(tree), Some(crusader), None] = burned else {
            panic!("{burned:?}");
        };
        // ScorchDelays 100 and 260 ms: past 3 and 7.8 frames.
        assert_eq!(crusader - tree, 4, "{burned:?}");
        let binding = player.binding("GenericTree").unwrap();
        let track = binding.tracks.iter().find(|t| t.id == 2).unwrap();
        assert_eq!(binding.state(track).unwrap().model, "PTDogwod01_B");
    }
}

/// `plan` posed at `clip`'s logic `frame` (ANIM_MODE_ONCE at the clip's own rate,
/// held on its last frame), or at the last frame when `frame` is None.
fn posed(
    vfs: &rgenerals_assets::vfs::VirtualFileSystem,
    model: &rgenerals_assets::w3d::LoadedModel,
    plan: &model::Plan,
    clip: &str,
    frame: Option<u32>,
) -> Option<model::Plan> {
    let path = rifle::clip_path(clip).ok()?;
    let clip = rgenerals_assets::w3d::animation::load(vfs, &path, model)
        .ok()?
        .clip;
    let last = clip.frame_count.saturating_sub(1) as f32;
    let at = frame.map_or(last, |f| {
        (f as f32 * clip.frame_rate as f32 / 30.0).min(last)
    });
    let pose = rgenerals_assets::w3d::animation::sample(model, &clip, at).ok()?;
    let mut plan = plan.clone();
    model::write_pose(&mut plan.vertices, &pose);
    Some(plan)
}
