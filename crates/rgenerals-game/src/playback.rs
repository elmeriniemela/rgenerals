//! Host-only pacing/controls. Every accepted tick calls the authoritative World.
use rgenerals_scenario::{Prepared, World};
use rgenerals_sim::Event;
use std::time::Duration;

const SPEEDS: [(u32, u32); 6] = [(1, 4), (1, 2), (1, 1), (2, 1), (4, 1), (8, 1)];

pub struct Playback {
    pub world: World,
    pub tick_limit: u32,
    pub paused: bool,
    pub recent: Vec<Event>,
    /// Per-template client model-condition state and animation tracks; `bind` adds
    /// them and `clear_bindings` removes them (both keep the name indices).
    pub model_states: Vec<(String, crate::draw_state::Binding)>,
    /// Each unit's first binding, and each `key:` prefix's bindings in order.
    binding_index: std::collections::HashMap<String, usize>,
    variant_index: std::collections::HashMap<String, Vec<usize>>,
    /// Each template's index by name.
    template_index: std::collections::HashMap<String, usize>,
    pub templates: std::sync::Arc<[rgenerals_sim::objects::ThingTemplate]>,
    pub checksums: Option<Vec<u32>>,
    /// The human player: the first object's owner that is not a map player.
    pub local: Option<u32>,
    /// The local player's PlayerTemplate.
    pub local_template: Option<String>,
    /// The resolved lobby slots (GameInfo's), in slot order.
    pub seats: Vec<rgenerals_scenario::Seat>,
    /// The observer command bar's looked-at player.
    pub observer: crate::observer::Observer,
    /// `GameSlot::isMuted` by slot: Diplomacy's mute buttons.
    pub muted: [bool; rgenerals_scenario::lan::MAX_SLOTS],
    pub control_bar: rgenerals_scenario::templates::ControlBar,
    /// Map objects' ambient sound customization (presentation only).
    pub map_ambient: std::collections::BTreeMap<u32, rgenerals_scenario::map_objects::MapAmbient>,
    /// startNewGame's trees and fluff settings.
    pub map_props: rgenerals_scenario::map_objects::MapProps,
    /// ControlBar CONTROL_BAR_STAGE_LOW (ButtonLarge toggles it; presentation only).
    pub bar_low: bool,
    /// ToggleControlBar (F9) hid ControlBarParent and the special power shortcuts.
    pub bar_hidden: bool,
    /// ShowControlBar's slide of ControlBarParent from the bottom (presentation only).
    pub bar_slide: crate::scene::Slide,
    /// The special power shortcut bar's slide-in (presentation only).
    pub shortcut_slide: crate::scene::Slide,
    /// The general button's flash (presentation only).
    pub general_star: crate::scene::GeneralStar,
    /// CAMEO_FLASH's command button flashes (presentation only).
    pub cameo_flash: crate::scene::CameoFlash,
    /// Drawable color tints (the disabled dark gray; presentation only).
    pub tints: crate::presentation::Tints,
    /// Stealth looks, pulses and heat vision (presentation only).
    pub stealth: crate::presentation::Stealth,
    /// Terrain decals under units: horde rings, chem suits, crates (presentation only).
    pub terrain_decals: crate::terrain_decal::TerrainDecals,
    /// The sound sources of the ticks since the host last took them (presentation
    /// only).
    pub sounds: crate::sounds::Pending,
    /// Client particle systems, stepped after every logic frame (presentation only).
    pub particles: Option<crate::particles::Particles>,
    /// Terrain cloud animation follows the unfrozen client frame, outside World.
    pub clouds: crate::terrain::Clouds,
    /// The map's trees as units push and topple them (presentation only).
    pub forest: crate::tree::Forest,
    pub props: crate::prop::Props,
    /// Tread and tire marks (presentation only).
    pub tracks: crate::tracks::Tracks,
    /// The map's shore waves (presentation only).
    pub waves: crate::waves::Waves,
    /// Jet and helicopter body sway (presentation only).
    pub sway: crate::sway::Sway,
    /// Multiplayer beacons' client state (BeaconClientUpdate, hideBeacon).
    pub beacons: crate::beacon::Beacons,
    /// The latest `flashAsSelected` of each drawable: logic frame and, for a capture
    /// target, the capturing player (presentation only).
    pub flashes: std::collections::HashMap<u32, (u32, Option<u32>)>,
    /// The local selection last frame, so newly selected drawables flash
    /// (`Drawable::friend_setSelected`'s onSelected).
    pub selected: Vec<u32>,
    /// InGameUI's messages, superweapon timers and floating text (presentation only).
    pub in_game: crate::ingame::InGameUi,
    /// The interactive client's retaliation option (`m_clientRetaliationModeEnabled`);
    /// replays and benchmarks have none and send nothing.
    pub retaliation: Option<bool>,
    /// Host timing of the ticks since the frame last took them (presentation only).
    pub laps: crate::perf::Laps,
    pub stepped: u32,
    pub worst_step: Duration,
    initial: World,
    credit: u128,
    speed: usize,
    /// GlobalData's `m_TiVOFastMode` (a replay's TOGGLE_FAST_FORWARD_REPLAY): no frame
    /// limit, and the display draws only on every 30th logic frame.
    pub fast_forward: bool,
    /// The local player's client-side AcademyStats counts (presentation only).
    pub academy: crate::shell::ClientAcademy,
    /// A LAN game's lockstep peer (TheNetwork): every frame waits for all players'
    /// commands, and local orders go out through it.
    pub network: Option<Network>,
    /// The lobby's FPS limit (reallyDoStart's MSG_NEW_GAME argument; 30 by default):
    /// one logic frame a rendered frame, at most this many a second, here at most the
    /// 60 Hz redraw.
    pub fps: u32,
    /// The last 30 redraws' rates (`updateAverageFPS`).
    fps_history: std::collections::VecDeque<f64>,
}
/// A LAN game's TheNetwork: the lockstep peer and its UDP socket on the game port.
pub struct Network {
    pub peer: rgenerals_scenario::network::Peer,
    socket: std::net::UdpSocket,
    addresses: Vec<Option<std::net::SocketAddr>>,
    /// The desync already reported.
    reported: bool,
    /// The host clock's origin (timeGetTime).
    started: std::time::Instant,
}
impl Network {
    pub fn new(start: &crate::shell::NetworkStart) -> std::io::Result<Self> {
        let socket = std::net::UdpSocket::bind(start.bind)?;
        socket.set_nonblocking(true)?;
        Ok(Self {
            peer: rgenerals_scenario::network::Peer::new(
                start.local,
                start.players.clone(),
                start.crc_interval,
                30,
            ),
            socket,
            addresses: start.addresses.clone(),
            reported: false,
            started: std::time::Instant::now(),
        })
    }
    /// Sends and drains the socket (`liteupdate`, as the map transfer screen does).
    pub fn exchange(&mut self) {
        if let Err(error) = self.peer.exchange_udp(&self.socket, &mut self.addresses) {
            crate::report!("Network: {error}");
        }
    }
    #[cfg(test)]
    pub fn local_addr(&self) -> std::net::SocketAddr {
        self.socket.local_addr().unwrap()
    }
    /// The game starts on a network the map transfer already used: its host clock
    /// starts over with the game.
    pub fn restart_clock(&mut self) {
        self.started = std::time::Instant::now();
    }
    /// Sends and drains the socket, then runs the next frame when it is ready.
    fn update(&mut self, world: &mut World, recent: &mut Vec<Event>) -> bool {
        self.peer
            .set_clock(self.started.elapsed().as_millis() as u64);
        if let Err(error) = self.peer.exchange_udp(&self.socket, &mut self.addresses) {
            crate::report!("Network: {error}");
        }
        let now = self.started.elapsed().as_millis() as u64;
        let ran = self.peer.update(world, now, |event| recent.push(event));
        if !self.reported
            && let Some(desync) = self.peer.desync()
        {
            self.reported = true;
            crate::report!("Network: CRC mismatch {desync:?}");
        }
        ran
    }
}
impl Playback {
    pub fn new(prepared: Prepared, verify: bool) -> Self {
        // ThePlayerList->getLocalPlayer(): the lobby's local slot, else the map's first
        // human side (a campaign's ThePlayer); a world without players takes its first
        // scenario player.
        let local = prepared.initial.core().local_player().or_else(|| {
            prepared
                .initial
                .actors()
                .iter()
                .map(|a| a.player)
                .find(|&p| p < rgenerals_sim::objects::MAP_PLAYER_BASE)
        });
        let registry_template = local.and_then(|l| {
            let registry = prepared.initial.core().players()?;
            let p = registry.player(l)?;
            (!p.faction.is_empty()).then(|| p.faction.clone())
        });
        Self {
            academy: Default::default(),
            local,
            local_template: prepared
                .player_templates
                .iter()
                .find(|(p, _)| Some(*p) == local)
                .map(|(_, t)| t.clone())
                .or(registry_template),
            seats: prepared.seats,
            observer: Default::default(),
            muted: Default::default(),
            control_bar: prepared.control_bar,
            map_ambient: prepared.map_ambient,
            map_props: prepared.map_props,
            bar_low: false,
            bar_hidden: false,
            bar_slide: Default::default(),
            shortcut_slide: Default::default(),
            general_star: Default::default(),
            cameo_flash: Default::default(),
            tints: Default::default(),
            stealth: Default::default(),
            terrain_decals: Default::default(),
            world: prepared.initial.clone(),
            initial: prepared.initial,
            tick_limit: prepared.tick_limit,
            paused: false,
            recent: vec![],
            sounds: Default::default(),
            particles: None,
            clouds: Default::default(),
            forest: Default::default(),
            props: Default::default(),
            tracks: Default::default(),
            waves: Default::default(),
            sway: Default::default(),
            beacons: Default::default(),
            flashes: Default::default(),
            selected: vec![],
            in_game: Default::default(),
            retaliation: None,
            laps: Default::default(),
            stepped: 0,
            worst_step: Duration::ZERO,
            model_states: vec![],
            binding_index: Default::default(),
            variant_index: Default::default(),
            template_index: (prepared.templates.iter().enumerate())
                .rev()
                .map(|(i, t)| (t.name.clone(), i))
                .collect(),
            templates: prepared.templates,
            checksums: verify.then(Vec::new),
            credit: 0,
            speed: 2,
            fast_forward: false,
            network: None,
            fps: 30,
            fps_history: Default::default(),
        }
    }
    /// Adds a unit's draw binding.
    pub fn bind(&mut self, unit: String, binding: crate::draw_state::Binding) {
        let index = self.model_states.len();
        self.binding_index.entry(unit.clone()).or_insert(index);
        // Keyed by the prefix before each `:`, so lookups need not build `key:`.
        for (at, _) in unit.match_indices(':') {
            let prefix = &unit[..at];
            self.variant_index
                .entry(prefix.into())
                .or_default()
                .push(index);
        }
        self.model_states.push((unit, binding));
    }
    /// The first template named `name`.
    pub fn template(&self, name: &str) -> Option<&rgenerals_sim::objects::ThingTemplate> {
        Some(&self.templates[*self.template_index.get(name)?])
    }
    /// Removes every draw binding.
    #[cfg(test)]
    pub fn clear_bindings(&mut self) {
        self.model_states.clear();
        self.binding_index.clear();
        self.variant_index.clear();
    }
    /// The first binding of `unit`.
    pub fn binding(&self, unit: &str) -> Option<&crate::draw_state::Binding> {
        Some(&self.model_states[*self.binding_index.get(unit)?].1)
    }
    /// The bindings whose unit starts with `key:` (auxiliary draws), in order.
    pub fn variants<'a>(
        &'a self,
        key: &str,
    ) -> impl Iterator<Item = &'a (String, crate::draw_state::Binding)> + 'a {
        (self.variant_index.get(key).into_iter().flatten()).map(|&i| &self.model_states[i])
    }
    pub fn finished(&self) -> bool {
        self.world.tick() >= self.tick_limit
    }
    pub fn speed_label(&self) -> &'static str {
        ["0.25X", "0.5X", "1X", "2X", "4X", "8X"][self.speed]
    }
    pub fn faster(&mut self) {
        self.speed = (self.speed + 1).min(SPEEDS.len() - 1);
        self.credit = 0;
    }
    pub fn slower(&mut self) {
        self.speed = self.speed.saturating_sub(1);
        self.credit = 0;
    }
    pub fn toggle_pause(&mut self) {
        self.paused = !self.paused;
        self.credit = 0;
    }
    pub fn restart(&mut self) {
        self.reset(self.initial.clone());
    }
    /// A save of this setup replaces the world (`GameState::loadGame`); presentation
    /// starts over from the loaded state.
    pub fn load(&mut self, saved: &str) -> Result<(), String> {
        let world = self.initial.restore(saved)?;
        self.reset(world);
        Ok(())
    }
    fn reset(&mut self, world: World) {
        self.world = world;
        self.credit = 0;
        self.recent.clear();
        self.sounds = Default::default();
        self.clouds = Default::default();
        self.forest.reset();
        self.props.reset();
        self.tracks.reset();
        self.sway.reset();
        self.tints.reset();
        self.tints.skip_flashes(self.world.core());
        self.cameo_flash.skip(self.world.core());
        self.stealth.reset();
        self.terrain_decals.reset();
        self.flashes.clear();
        self.selected.clear();
        self.in_game.reset();
        self.in_game.skip_requests(self.world.core());
        self.academy = Default::default();
        if let Some(particles) = &mut self.particles {
            particles.reset();
        }
        let inputs = crate::draw_state::Inputs::new(&self.world, self.local, &self.sway);
        for (_, binding) in &mut self.model_states {
            binding.reset();
            binding.step(&self.world, &inputs);
        }
        if let Some(checksums) = &mut self.checksums {
            checksums.clear();
        }
    }
    /// handleLocalPlayerLeaving: the leave goes out to the other peers at once.
    /// The disconnect screen's Quit (`Network::quitGame`): the others drop the
    /// local slot at once.
    pub fn quit_network(&mut self) {
        if let Some(network) = &mut self.network {
            network.peer.quit();
            if let Err(error) = network
                .peer
                .exchange_udp(&network.socket, &mut network.addresses)
            {
                crate::report!("Network: {error}");
            }
        }
    }
    pub fn leave_network(&mut self) {
        let tick = self.world.tick();
        if let Some(network) = &mut self.network {
            network.peer.leave(tick);
            if let Err(error) = network
                .peer
                .exchange_udp(&network.socket, &mut network.addresses)
            {
                crate::report!("Network: {error}");
            }
        }
    }
    pub fn single_step(&mut self) {
        self.paused = true;
        self.credit = 0;
        self.tick();
    }
    /// `time_multiplier` is the view's `m_timeMultiplier`: above 1 the original runs
    /// the logic unlimited and draws one frame in that many at most 33 a second, so
    /// that many logic frames pass a drawn frame.
    pub fn advance(&mut self, elapsed: Duration, time_multiplier: i32) {
        self.display_frame(elapsed);
        if self.paused || self.finished() {
            return;
        }
        if self.fast_forward {
            // W3DDisplay::draw skips frames unless `getFrame() % 30 == 1`, and
            // GameEngine::update drops its frame limit: one redraw per 30 frames.
            self.credit = 0;
            loop {
                self.tick();
                let tick = self.world.tick();
                if tick % 30 == 1 || self.finished() || self.paused {
                    return;
                }
            }
        }
        let (mut numerator, denominator) = SPEEDS[self.speed];
        if time_multiplier > 1 {
            numerator *= time_multiplier as u32;
        }
        // SET_FPS_LIMIT replaces the lobby's limit; 0 restores it.
        let script = (self.world.core().script_engine())
            .and_then(|e| e.presentation.fps_limit)
            .filter(|&f| f != 0);
        let mut rate = script.unwrap_or(self.fps).clamp(15, 60);
        // Network::timeForNewFrame: the packet router's frame rate, a tenth slower
        // while self-slugging.
        let (mut stretch, mut shrink) = (1, 1);
        let display_fps = self.display_fps();
        if let Some(network) = &mut self.network {
            network.peer.set_display_fps(display_fps);
            rate = network.peer.frame_rate().clamp(1, 60);
            if network.peer.slugged() {
                (stretch, shrink) = (11, 10);
            }
        }
        self.credit += elapsed.as_nanos() * u128::from(rate * numerator) * shrink;
        let threshold = 1_000_000_000 * u128::from(denominator) * stretch;
        // GameEngine::update runs one logic frame per rendered frame, so a slow
        // machine slows the game instead of bunching frames. Redraws run twice the
        // speed's tick rate at most (30 Hz logic behind 60 Hz redraws, with jitter);
        // a slower window drops the excess credit. Ticks are never skipped.
        let most = 2 * (numerator * rate).div_ceil(30 * denominator);
        let mut ran = 0;
        while self.credit >= threshold && !self.finished() && !self.paused && ran < most {
            self.credit -= threshold;
            self.tick();
            ran += 1;
        }
        if ran == most {
            self.credit %= threshold;
        }
    }
    /// W3DDisplay::updateAverageFPS: a redraw `elapsed` after the last one joins the
    /// last 30 frames' rates, unless it took over half a second.
    fn display_frame(&mut self, elapsed: Duration) {
        let seconds = elapsed.as_secs_f64();
        if seconds > 0.0 && seconds <= 0.5 {
            if self.fps_history.len() == 30 {
                self.fps_history.pop_front();
            }
            self.fps_history.push_back(1.0 / seconds);
        }
    }
    /// W3DDisplay::getAverageFPS (30 before any frame).
    pub fn display_fps(&self) -> f32 {
        if self.fps_history.is_empty() {
            return 30.0;
        }
        (self.fps_history.iter().sum::<f64>() / self.fps_history.len() as f64) as f32
    }
    fn tick(&mut self) {
        if self.finished() {
            return;
        }
        let stepping = std::time::Instant::now();
        let before = self.world.tick();
        if let Some(network) = &mut self.network {
            // Network::update, then the frame once every player's commands are in.
            if !network.update(&mut self.world, &mut self.recent) {
                return;
            }
        } else {
            self.world.step(|event| self.recent.push(event));
        }
        let spent = stepping.elapsed();
        self.laps.add("sim", spent);
        self.laps.start();
        self.stepped += 1;
        self.worst_step = self.worst_step.max(spent);
        self.clouds.step();
        // GameClient::update skips drawables and particle systems while time is
        // frozen; the terrain visuals and the views keep updating.
        if self.world.tick() == before {
            return;
        }
        // Player::update for the local player: on every whole second it posts
        // MSG_ENABLE_RETALIATION_MODE for the next frame while the option differs.
        let frame = self.world.tick() - 1;
        if let (Some(local), Some(option)) = (self.local, self.retaliation)
            && frame.is_multiple_of(30)
            && self.world.core().retaliation_mode(local) != option
            && let Err(error) = crate::input::send(
                self,
                rgenerals_sim::objects::Message::EnableRetaliationMode { enabled: option },
            )
        {
            crate::report!("input rejected: {error}");
        }
        self.sounds.frame(self.world.core());
        self.laps.lap("audio");
        let now = self.world.tick();
        let house = self.control_bar.selection_flash_house_color;
        for notice in self.world.core().notices() {
            match *notice {
                rgenerals_sim::objects::Notice::ClearScenery { .. } => {
                    self.forest.clear(notice);
                    self.props.clear(notice);
                }
                rgenerals_sim::objects::Notice::CaptureFlash { target, player } => {
                    self.flashes.insert(target, (now, player));
                }
                // GameLogicDispatch's MSG_PLACE_BEACON messages: the placement to
                // whoever sees the beacon, GUI:TooManyBeacons to the placer alone,
                // and GUI:BeaconPlacementFailed to everyone.
                rgenerals_sim::objects::Notice::BeaconPlaced { player, .. } => {
                    let core = self.world.core();
                    if crate::beacon::shown_to(core, self.local, player) {
                        let bar = &self.control_bar;
                        let name = crate::scene::player_name(core, bar, player).unwrap_or_default();
                        let text = crate::ingame::format(
                            crate::ingame::text(bar, "GUI:BeaconPlaced"),
                            &[crate::ingame::Arg::Str(&name)],
                        );
                        self.in_game.add_message_text(bar, text, now);
                    }
                }
                rgenerals_sim::objects::Notice::BeaconRefused {
                    player, too_many, ..
                } => {
                    if !too_many {
                        self.in_game
                            .message(&self.control_bar, "GUI:BeaconPlacementFailed", now);
                    } else if Some(player) == self.local {
                        self.in_game
                            .message(&self.control_bar, "GUI:TooManyBeacons", now);
                    }
                }
                rgenerals_sim::objects::Notice::SelectionFlash { target } => {
                    let player = house
                        .then(|| self.world.core().object(target).map(|o| o.actor.player))
                        .flatten();
                    self.flashes.insert(target, (now, player));
                }
                _ => {}
            }
        }
        if let Some(local) = self.local {
            let core = self.world.core();
            let selection = core.selection(local);
            // flashAsSelected: white, or getIndicatorColor with SelectionFlashHouseColor.
            let color = |id: u32| {
                self.control_bar
                    .selection_flash_house_color
                    .then(|| core.object(id).map(|o| o.actor.player))
                    .flatten()
            };
            for &id in selection {
                if !self.selected.contains(&id) {
                    self.flashes.insert(id, (now, color(id)));
                    // Drawable::onSelected's clientVisibleContainedFlashAsSelected.
                    for rider in core.flashed_riders(id) {
                        self.flashes.insert(rider, (now, color(rider)));
                    }
                }
            }
            self.selected = selection.to_vec();
        }
        self.flashes
            .retain(|_, (tick, _)| now.saturating_sub(*tick) < 8);
        let (core, bar, local) = (self.world.core(), &self.control_bar, self.local);
        self.in_game.frame(
            core,
            bar,
            local,
            |owner| crate::presentation::house_of(bar, local, owner),
            |id| crate::scene::player_name(core, bar, id),
        );
        // popupMessage's setGamePaused(TRUE) stops the frames at once.
        if std::mem::take(&mut self.in_game.pause_request) {
            self.paused = true;
        }
        let tree_fx = self.forest.step(self.world.core(), self.local);
        self.laps.lap("forest");
        self.sway.step(self.world.core());
        let (core, bar, local) = (self.world.core(), &self.control_bar, self.local);
        self.tints.step(core, |id| {
            core.object(id).map_or([1.0; 3], |o| {
                crate::presentation::indicator_color(core, bar, local, o)
            })
        });
        self.stealth.step(self.world.core(), self.local);
        self.terrain_decals.step(self.world.core());
        let inputs = crate::draw_state::Inputs::new(&self.world, self.local, &self.sway);
        for (_, binding) in &mut self.model_states {
            binding.step(&self.world, &inputs);
            for t in &binding.tracks {
                use crate::sounds::TruckSound;
                let v = &t.vehicle;
                if v.landing {
                    self.sounds.trucks.push((t.id, TruckSound::Landing));
                }
                if let Some(on) = v.powerslide_sound {
                    self.sounds.trucks.push((t.id, TruckSound::Powerslide(on)));
                }
            }
        }
        self.laps.lap("states");
        // Each drawable's main W3DModelDraw state, for bindTrack in setModelState.
        let mut states = std::collections::HashMap::new();
        for (unit, binding) in &self.model_states {
            if !unit.contains(':') {
                for t in &binding.tracks {
                    states.entry(t.id).or_insert(t.current);
                }
            }
        }
        self.tracks.step(self.world.core(), self.local, |id| {
            states.get(&id).copied().flatten()
        });
        self.laps.lap("tracks");
        self.beacons.notices(self.world.core(), self.local);
        {
            let bar = &self.control_bar;
            let local = self.local;
            let mut particles = self.particles.as_mut();
            self.beacons.step(self.world.core(), |id, owner| {
                let [r, g, b] = crate::presentation::house_of(bar, local, owner)
                    .map(|v| (v * 255.0).round() as u8);
                particles.as_mut()?.beacon_smoke(id, [r, g, b])
            });
            for system in self.beacons.stopped() {
                if let Some(p) = particles.as_mut() {
                    p.stop(system);
                }
            }
            self.sounds
                .beacon_pulses
                .extend_from_slice(&self.beacons.pulses);
        }
        if let Some(particles) = &mut self.particles {
            particles.model_frame(&self.model_states, self.world.core());
            self.laps.lap("particle models");
            particles.vehicle_frame(&self.model_states);
            self.laps.lap("particle vehicles");
            let scene = crate::particles::Scene {
                core: self.world.core(),
                local: self.local,
                reveal: false,
            };
            // W3DPoliceCarDraw's light, eight above the drawable. The original's ambient
            // is half its diffuse; the light model here has one color.
            let mut police = std::collections::HashSet::new();
            for (_, binding) in &self.model_states {
                for t in &binding.tracks {
                    let (Some((_, color)), Some(o)) = (t.police, self.world.core().object(t.id))
                    else {
                        continue;
                    };
                    let p = o.position;
                    particles
                        .lights
                        .own(t.id, [p[0], p[1], p[2] + 8.0], color, [3.0, 20.0]);
                    police.insert(t.id);
                }
            }
            particles.lights.release(|id| police.contains(&id));
            // W3DDebrisDraw: FXFinal at the drawable as it enters FINAL.
            for (_, binding) in &self.model_states {
                for t in binding.tracks.iter().filter(|t| t.debris_fx.is_some()) {
                    let Some((m, _)) = scene.object(t.id) else {
                        continue;
                    };
                    particles.fx_at(
                        t.debris_fx.as_ref().unwrap(),
                        m.translation(),
                        &m,
                        &scene,
                        None,
                    );
                }
            }
            for (fx, at) in &tree_fx {
                let mut m = rgenerals_sim::matrix::IDENTITY;
                crate::particles::set_translation(&mut m, *at);
                particles.fx_at(fx, *at, &m, &scene, None);
            }
            particles.step(&scene, &mut self.laps);
            self.sounds.fx.append(&mut particles.sounds);
        }
        self.laps.lap("particles");

        // Presentation history only; no event feeds back into the world.
        if self.recent.len() > 12 {
            self.recent.drain(..self.recent.len() - 12);
        }
        // A host that does not listen keeps only the latest second.
        let s = &mut self.sounds;
        if s.shots.len() > 256 {
            s.shots.drain(..s.shots.len() - 256);
        }
        if s.fx.len() > 256 {
            s.fx.drain(..s.fx.len() - 256);
        }
        if s.trucks.len() > 256 {
            s.trucks.drain(..s.trucks.len() - 256);
        }
        if s.notices.len() > 1024 {
            s.notices.drain(..s.notices.len() - 1024);
        }
        if let Some(checksums) = &mut self.checksums {
            checksums.push(self.world.checksum());
        }
        self.laps.lap("history");
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use rgenerals_sim::Definitions;

    /// Synthetic three-Ranger object world (no terrain): HUD and restart checks.
    const OBJECT_WORLD: &str = r#"{"schema_version": 2, "rules": "zero_hour_1_04_source_subset_v1",
        "seed": 1, "tick_limit": 400,
        "messages": [{"tick": 0, "player": 1, "message": {"type": "create_selected_group", "new_group": true, "objects": [91]}},
                     {"tick": 0, "player": 1, "message": {"type": "do_attack_object", "target": 7}}],
        "objects": [
          {"id": 91, "player": 1, "unit": "AmericaInfantryRanger", "position": [950.0, 1350.0, 0.0], "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}, "module_tags": ["ModuleTag_03", "ModuleTag_06"]},
          {"id": 7, "player": 2, "unit": "AmericaInfantryRanger", "position": [1040.0, 1350.0, 0.0], "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}, "module_tags": ["ModuleTag_03", "ModuleTag_06"]},
          {"id": 42, "player": 2, "unit": "AmericaInfantryRanger", "position": [1200.0, 1350.0, 0.0], "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}, "module_tags": ["ModuleTag_03", "ModuleTag_06"]}]}"#;

    /// The synthetic object world with optional extra messages.
    fn object_playback(extra: Vec<rgenerals_sim::objects::MessageRecord>) -> Playback {
        use rgenerals_sim::{geometry::RangeDefinition, objects};
        let mut source: objects::Scenario = serde_json::from_str(OBJECT_WORLD).unwrap();
        source.messages.extend(extra);
        let definitions = Definitions {
            unit: "AmericaInfantryRanger".into(),
            excluded_modules: vec![],
            weapon_lock_shared: false,
            reload_time_shared: false,
            weapon_slots: None,
            slots: [
                Some(rgenerals_sim::SlotWeapon {
                    weapon: "synthetic".into(),
                    damage: 5.0,
                    damage_type: rgenerals_sim::damage_types::DamageType::SmallArms,
                    delay_frames: 3,
                    reload_frames: 21,
                    clip_size: 3,
                    pre_attack_delay: 0,
                    pre_attack_per_clip: false,
                    pre_attack_per_attack: false,
                    leech_range: false,
                    scatter_targets: vec![],
                    request_assist_range: 0.0,
                    continue_attack_range: 0.0,
                    death_type: "NORMAL".into(),
                    auto_reload_when_idle: 0,
                    follows_waypoints: false,
                    continuous_fire: [i32::MAX; 2],
                    continuous_fire_coast: 0,
                    aim_delta: 0.0,
                    return_to_base: false,
                    shows_ammo_pips: false,
                    damage_status: None,
                    attack_garrisoned: false,
                    weapon_speed: None,
                    laser_scatter: None,
                    fire_ocl: Default::default(),
                    blast: None,
                    blast_at_self: false,
                    delay_max: 0,
                    range: Some(RangeDefinition {
                        attack_range: 100.0,
                        minimum_range: 0.0,
                        bounding_circle_radius: 7.0,
                    }),
                    projectile: None,
                    bonus: None,
                    anti: rgenerals_sim::weapon_set::ANTI_GROUND,
                }),
                None,
                None,
            ],
        };
        let module = |data, interfaces| objects::ModuleSpec {
            data,
            interfaces,
            phase: rgenerals_sim::scheduler::Phase::Initial,
            construct: vec![],
            created: vec![],
            helper: false,
        };
        let templates: std::sync::Arc<[_]> = vec![objects::ThingTemplate {
            kind_of: vec!["SELECTABLE".into()],
            name: "AmericaInfantryRanger".into(),
            weapon_sets: vec![rgenerals_sim::weapon_set::SetSpec {
                definitions: Some(definitions),
                ..Default::default()
            }],
            armor_sets: vec![rgenerals_sim::armor::SetSpec {
                armor: Some(Default::default()),
                ..Default::default()
            }],
            modules: vec![
                module(
                    objects::ModuleData::ActiveBody {
                        tag: "ModuleTag_03".into(),
                        max_health: 180.0,
                        initial_health: 180.0,
                        hive: vec![],
                        swallow: vec![],
                        subdual: None,
                        life: Default::default(),
                    },
                    objects::MODULEINTERFACE_BODY,
                ),
                module(
                    objects::ModuleData::AiUpdate {
                        deliver: false,
                        script_delivery: None,
                        railed: None,
                        flight_deck: false,
                        transport: false,
                        tag: "ModuleTag_06".into(),
                        dozer_bored_frames: None,
                        dozer: None,
                        forbid_player_commands: false,
                        locomotor_sleep: rgenerals_sim::scheduler::SLEEP_FOREVER,
                        force_idle_frames: 1,
                        mood: None,
                        turrets: vec![],
                        jet: None,
                        hack: None,
                        deploy: None,
                        assault: None,
                        wander: false,
                        chinook: None,
                    },
                    objects::MODULEINTERFACE_UPDATE,
                ),
            ],
            ..Default::default()
        }]
        .into();
        let core = objects::World::new(&source, templates.clone()).unwrap();
        Playback::new(
            Prepared {
                tick_limit: source.tick_limit,
                initial: core.into(),
                templates,
                map: None,
                expect: vec![],
                map_objects: 0,
                map_props: Default::default(),
                control_bar: Default::default(),
                player_templates: vec![],
                seats: vec![],
                colors: vec![],
                map_ambient: Default::default(),
            },
            true,
        )
    }
    pub(crate) fn playback() -> Playback {
        object_playback(vec![])
    }
    /// Synthetic: the kept session is the source scenario with this session's
    /// messages, ending at the tick reached and without the source's expectations.
    #[test]
    fn the_session_ends_at_the_tick_reached() {
        let mut player = playback();
        for _ in 0..10 {
            player.single_step();
        }
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target")
            .join(format!("session-export-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut source: serde_json::Value = serde_json::from_str(OBJECT_WORLD).unwrap();
        source["expect"] = serde_json::json!({"ticks": 1});
        let to = dir.join("sessions/session.json");
        let export = |player: &Playback| {
            crate::input::write_session(&crate::input::session(&source, player), &to).unwrap();
        };
        export(&player);
        let saved: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&to).unwrap()).unwrap();
        assert_eq!(saved["tick_limit"], 10);
        assert_eq!(saved["messages"].as_array().unwrap().len(), 2);
        assert!(saved.get("expect").is_none());
        assert_eq!(saved["objects"], source["objects"]);
        // A command queued this frame runs on the next tick, which the session keeps.
        let stop = rgenerals_sim::objects::MessageRecord {
            tick: 10,
            player: 1,
            message: rgenerals_sim::objects::Message::DoStop,
        };
        player.world.core_mut().queue_message(stop).unwrap();
        export(&player);
        let saved: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&to).unwrap()).unwrap();
        assert_eq!(saved["tick_limit"], 11);
        let replay: rgenerals_sim::objects::Scenario = serde_json::from_value(saved).unwrap();
        assert_eq!(replay.messages.last().unwrap().tick, 10);
        std::fs::remove_dir_all(&dir).unwrap();
    }
    /// Synthetic: a save file of the running world loads into a fresh playback of the
    /// same setup at the saved tick and plays on to the same checksums; a replay file
    /// of the session plays to the same final checksum from the start.
    #[test]
    fn saves_and_replays_continue_the_same_game() {
        let mut player = playback();
        for _ in 0..30 {
            player.single_step();
        }
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target")
            .join(format!("saves-{}", std::process::id()));
        let source: serde_json::Value = serde_json::from_str(OBJECT_WORLD).unwrap();
        let info = crate::persist::SaveInfo::default();
        let world = player.world.core().save();
        let path = crate::persist::write_save(&dir, None, &info, &source, &world).unwrap();
        let replay = crate::persist::replay_path(&dir, crate::persist::LAST_REPLAY);
        let header = crate::persist::ReplayHeader::default();
        let session = crate::input::session(&source, &player);
        crate::persist::write_replay(&replay, &header, &session).unwrap();
        for _ in 0..30 {
            player.single_step();
        }
        let mut loaded = playback();
        let (_, saved) = crate::persist::read_save(&path).unwrap();
        loaded.load(&saved).unwrap();
        assert_eq!(loaded.world.tick(), 30);
        for _ in 0..30 {
            loaded.single_step();
        }
        assert_eq!(loaded.world.checksum(), player.world.checksum());
        // Restart goes back to the setup, not to the loaded state.
        loaded.restart();
        assert_eq!(loaded.world.tick(), 0);
        let (_, recorded) = crate::persist::read_replay(&replay).unwrap();
        let scenario: rgenerals_sim::objects::Scenario = serde_json::from_value(recorded).unwrap();
        assert_eq!(scenario.tick_limit, 30);
        let mut again = playback();
        while again.world.tick() < scenario.tick_limit {
            again.single_step();
        }
        let mut first = playback();
        for _ in 0..30 {
            first.single_step();
        }
        assert_eq!(again.world.checksum(), first.world.checksum());
        std::fs::remove_dir_all(&dir).unwrap();
    }
    /// Synthetic: the attacking Ranger's shots wait for the sound host, and restart
    /// drops them.
    #[test]
    fn ticks_collect_shot_sounds() {
        let mut player = playback();
        for _ in 0..60 {
            player.single_step();
        }
        let shots = &player.sounds.shots;
        assert!(shots.iter().any(|s| s.source == 91), "{shots:?}");
        player.restart();
        assert!(player.sounds.shots.is_empty());
    }
    #[test]
    fn object_hud_handles_paused_start_stop_and_restart_without_range_queries() {
        let mut player = object_playback(vec![rgenerals_sim::objects::MessageRecord {
            tick: 1,
            player: 1,
            message: rgenerals_sim::objects::Message::DoStop,
        }]);
        player.toggle_pause();
        let draw = |player: &Playback| {
            let checksum = player.world.checksum();
            let _ = crate::scene::draw(&crate::scene::Hud::idle(player));
            assert_eq!(player.world.checksum(), checksum);
        };
        assert!(player.world.range_queries().unwrap().is_empty());
        draw(&player);
        player.advance(Duration::from_secs(1), 1);
        assert_eq!(player.world.tick(), 0);
        player.single_step();
        assert_eq!(player.world.range_queries().unwrap().len(), 1);
        draw(&player);
        player.single_step();
        assert!(player.world.range_queries().unwrap().is_empty());
        draw(&player);
        player.restart();
        assert!(player.world.range_queries().unwrap().is_empty());
        draw(&player);
    }
    #[test]
    fn pacing_pause_step_speed_restart_and_presentation_match_every_headless_tick() {
        let mut player = playback();
        let mut headless = player.world.clone();
        let mut expected = vec![];
        for _ in 0..player.tick_limit {
            headless.step(|_| {});
            expected.push(headless.checksum());
        }
        player.toggle_pause();
        player.advance(Duration::from_secs(10), 1);
        assert_eq!(player.world.tick(), 0);
        player.single_step();
        assert_eq!(player.world.checksum(), expected[0]);
        player.toggle_pause();
        let mut frame = 0;
        while !player.finished() {
            player.advance(Duration::from_millis([7, 33, 250, 2, 48][frame % 5]), 1);
            player.faster();
            if frame % 3 == 0 {
                player.slower();
            }
            // Presentation reads do not change authoritative state.
            let _ = player.world.attack_states();
            let _ = player.world.scheduler().unwrap().heap();
            frame += 1;
        }
        assert!(player.finished());
        assert_eq!(player.checksums.as_ref().unwrap(), &expected);
        player.single_step();
        assert_eq!(player.checksums.as_ref().unwrap().len(), 400);
        player.restart();
        assert!(player.checksums.as_ref().unwrap().is_empty());
        assert!(player.recent.is_empty());
        while !player.finished() {
            player.single_step();
        }
        assert_eq!(player.checksums.as_ref().unwrap(), &expected);
    }
    #[test]
    fn combat_indicators_follow_events_and_restart_without_mutating_world() {
        let mut player = playback();
        let start = crate::presentation::actors(&player);
        assert_eq!(start.iter().map(|a| a.id).collect::<Vec<_>>(), [91, 7, 42]);
        assert!(start.iter().all(|a| !a.shot_flash && !a.hit_flash));
        let mut headless = player.world.clone();
        while player.recent.is_empty() {
            player.single_step();
            headless.step(|_| {});
        }
        let event = player.recent.last().unwrap().clone();
        let shot = crate::presentation::actors(&player);
        assert!(
            shot.iter()
                .find(|a| a.id == event.source)
                .unwrap()
                .shot_flash
        );
        let hit = shot.iter().find(|a| a.id == event.target).unwrap();
        assert!(hit.hit_flash);
        assert_eq!(hit.health, event.health);
        player.advance(Duration::from_secs(10), 1); // single-step paused the host
        assert_eq!(crate::presentation::actors(&player), shot);
        while !player.finished() {
            player.single_step();
            headless.step(|_| {});
            let before = player.world.checksum();
            let shown = crate::presentation::actors(&player);
            for (shown, actual) in shown.iter().zip(player.world.actors()) {
                assert_eq!(
                    (shown.id, shown.health, shown.shots, shown.ammo),
                    (actual.id, actual.health, actual.shots, actual.ammo)
                );
                assert_eq!(shown.phase == "HEALTH ZERO", actual.health == 0.0);
            }
            assert_eq!(player.world.checksum(), before);
            assert_eq!(before, headless.checksum());
        }
        assert!(
            crate::presentation::actors(&player)
                .iter()
                .all(|a| !a.shot_flash && !a.hit_flash)
        );
        player.restart();
        assert_eq!(crate::presentation::actors(&player), start);
    }
}

#[cfg(test)]
mod installed_network {
    use super::*;
    use rgenerals_scenario::lan;

    /// Two American players of a Tournament Desert LAN game, each with its own seat
    /// and UDP socket on its 127.0.0.x address, on the given teams.
    fn lan_pair(
        vfs: &rgenerals_assets::vfs::VirtualFileSystem,
        ips: [[u8; 4]; 2],
        teams: [i32; 2],
    ) -> Vec<Playback> {
        lan_game(vfs, &ips, &teams, &[None, None])
    }
    /// A Tournament Desert LAN game of human slots, each with its own seat and UDP
    /// socket on its 127.0.0.x address, team, and PlayerTemplate index (None:
    /// American).
    fn lan_game(
        vfs: &rgenerals_assets::vfs::VirtualFileSystem,
        ips: &[[u8; 4]],
        teams: &[i32],
        templates: &[Option<i32>],
    ) -> Vec<Playback> {
        let store = rgenerals_scenario::templates::Store::new(vfs).unwrap();
        let factions: Vec<String> = store.factions().into_iter().map(|f| f.name).collect();
        let ips: Vec<_> = ips.iter().map(|&ip| std::net::Ipv4Addr::from(ip)).collect();
        let usa = factions.iter().position(|f| f == "FactionAmerica").unwrap() as i32;
        let count = ips.len();
        (0..count)
            .map(|local| {
                let mut game = lan::GameInfo::new(u32::from(ips[local]), 10_000);
                game.enter_game(7);
                game.map = "maps/tournament desert/tournament desert.map".into();
                for (i, ip) in ips.iter().enumerate() {
                    let mut slot = lan::GameSlot::with_state(
                        lan::SlotState::Player,
                        &format!("P{i}"),
                        u32::from(*ip),
                    );
                    slot.template = templates[i].unwrap_or(usa);
                    slot.start = if slot.template == lan::OBSERVER {
                        -1
                    } else {
                        i as i32
                    };
                    slot.team = teams[i];
                    game.set_slot(i, slot);
                }
                let prepared =
                    rgenerals_scenario::load_value(vfs, game.scenario(&factions)).unwrap();
                let mut player = Playback::new(prepared, false);
                let things = rgenerals_assets::data::Things::build(store.catalog()).unwrap();
                player.beacons.load_specs(&player.templates, &things);
                let start = crate::shell::NetworkStart {
                    local,
                    players: game.network_players(),
                    addresses: (0..lan::MAX_SLOTS)
                        .map(|i| (i < count && i != local).then(|| (ips[i], lan::GAME_PORT).into()))
                        .collect(),
                    bind: lan::bind_address(ips[local], lan::GAME_PORT),
                    crc_interval: 1,
                };
                player.network = Some(Network::new(&start).unwrap());
                player
            })
            .collect()
    }
    /// Both playbacks to `tick`, calling `each` after every round.
    fn run_to(players: &mut [Playback], tick: u32, mut each: impl FnMut(&mut [Playback])) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while players.iter().any(|p| p.world.tick() < tick) {
            assert!(
                std::time::Instant::now() < deadline,
                "the playbacks stalled"
            );
            for player in players.iter_mut() {
                if player.world.tick() < tick {
                    player.tick();
                }
            }
            each(players);
        }
    }

    /// Local integration (startNewGame's observer slot, setControlBarSchemeByPlayer,
    /// ControlBarObserver.cpp): two American players and an observer. The observer
    /// sees the whole map, takes no part in the victory conditions and gets the
    /// observer bar without beacon or idle worker buttons: ButtonPlayer0/1 list the
    /// players with their EnabledImage and ObsPlayerLabel, a click looks at a player
    /// (counts, money), and ButtonCancel returns to the list.
    #[test]
    fn lan_observer_lists_the_players_and_looks_at_one() {
        use crate::scene::{Action, hit_test};
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let ips = [[127, 0, 0, 13], [127, 0, 0, 14], [127, 0, 0, 15]];
        let templates = [None, None, Some(lan::OBSERVER)];
        let mut players = lan_game(vfs, &ips, &[-1, -1, -1], &templates);
        run_to(&mut players, 40, |_| {});
        let p = &mut players[2];
        assert_eq!(p.local, Some(3));
        let core = p.world.core();
        assert!(core.players().unwrap().player(3).unwrap().is_observer());
        assert!(
            core.objects().all(|o| o.actor.player != 3),
            "observers place nothing"
        );
        let enemy = (core.objects())
            .find(|o| o.actor.player == 1)
            .unwrap()
            .position;
        assert_eq!(
            core.shroud_status(3, [enemy[0], enemy[1]]),
            Some(rgenerals_sim::shroud::Status::Clear)
        );
        assert!(core.radar_forced());
        assert_eq!(core.local_victory_state(), [false; 3]);
        assert!(crate::observer::bar_on(p));
        assert!(!crate::scene::beacon_button(p));
        assert!(!crate::observer::bar_on(&players[0]));
        // Diplomacy: the observer's status is GUI:PlayerObserver.
        let rows = crate::scene::diplomacy_rows(&players[2]);
        let observer = &rows[2];
        assert!(!observer.alive && observer.observer);
        assert!(rows[0].alive && !rows[0].observer);
        assert_ne!(observer.status, rows[0].status);
        let p = &mut players[2];
        let rows = crate::observer::rows(p);
        let names: Vec<_> = rows.iter().map(|r| (r.player, r.name.as_str())).collect();
        assert_eq!(names, [(1, "P0"), (2, "P1")]);
        assert_eq!(rows[0].image.as_deref(), Some("SSObserverUSA"));
        assert!(rows[1].label.contains("P1"), "{}", rows[1].label);
        let center = |p: &Playback, name: &str| {
            let w = (p.control_bar.windows.iter())
                .find(|w| w.name == format!("ControlBar.wnd:{name}"))
                .unwrap();
            let [x0, y0, x1, y1] = w.rect.map(|v| v as f32);
            [(x0 + x1) / 2.0, (y0 + y1) / 2.0]
        };
        let hit = |p: &Playback, name: &str| hit_test(p, None, false, center(p, name));
        assert_eq!(hit(p, "ButtonPlayer1"), Some(Action::ObserverPlayer(1)));
        assert_eq!(crate::observer::shown_player(p), None);
        p.observer.look_at(p.world.core(), rows[1].player);
        assert_eq!(crate::observer::shown_player(p), Some(2));
        let [units, buildings, killed, lost] = p.observer.counts;
        assert!(
            units >= 1 && buildings >= 1 && killed == 0 && lost == 0,
            "{:?}",
            p.observer.counts
        );
        assert_eq!(hit(p, "ButtonCancel"), Some(Action::ObserverCancel));
        assert_eq!(hit(p, "ButtonPlayer1"), Some(Action::Panel));
        let canvas = crate::scene::draw(&crate::scene::Hud::idle(p));
        assert!(!canvas.vertices.is_empty());
        let core = p.world.core();
        p.observer.update(core);
        let money = (core.construction_report().unwrap().players)[&rows[1].player].money;
        p.observer.cancel();
        assert_eq!(hit(p, "ButtonPlayer0"), Some(Action::ObserverPlayer(0)));
        // InGameUI::update leaves MoneyDisplay's last text while nobody is looked at.
        p.observer.update(p.world.core());
        assert_eq!(p.observer.money, Some(money));
    }

    /// Local integration (MSG_PLACE_BEACON, populateBeacon, EditBeaconText's
    /// GEM_EDIT_DONE, MSG_SET_BEACON_TEXT, MSG_REMOVE_BEACON, BeaconClientUpdate):
    /// P1 places a beacon its ally sees pulse on the radar, selects it, which gives the
    /// beacon window its empty text entry, types a caption that reaches both worlds,
    /// then deletes the beacon everywhere.
    #[test]
    fn lan_beacon_takes_a_caption_and_is_deleted() {
        use crate::beacon::{EntryAction, EntryKey};
        use rgenerals_sim::objects::Message;
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let mut players = lan_pair(vfs, [[127, 0, 0, 9], [127, 0, 0, 10]], [0, 0]);
        assert!(crate::scene::beacon_button(&players[1]));
        assert!(crate::scene::beacon_enabled(&players[1]));
        run_to(&mut players, 10, |_| {});
        let at = players[1]
            .world
            .core()
            .objects()
            .find(|o| o.actor.player == 2)
            .unwrap()
            .position;
        crate::input::send(&mut players[1], Message::PlaceBeacon { position: at }).unwrap();
        let mut pulsed = false;
        run_to(&mut players, 120, |p| {
            pulsed |= !p[0].beacons.pulses.is_empty()
        });
        assert!(pulsed, "the ally's radar pulses");
        let core = players[1].world.core();
        let beacon = core.beacon_template(2).unwrap().to_owned();
        let id = (core.objects())
            .find(|o| players[1].templates[o.template].name == beacon)
            .map(|o| o.actor.id)
            .unwrap();
        let select = Message::CreateSelectedGroup {
            new_group: true,
            objects: vec![id],
        };
        crate::input::send(&mut players[1], select).unwrap();
        run_to(&mut players, 160, |_| {});
        let p = &mut players[1];
        assert_eq!(crate::scene::selected_beacon(p), Some(id));
        p.beacons.follow(p.world.core(), Some(id), p.local);
        assert_eq!(p.beacons.entry, Some((id, String::new())));
        for key in [
            EntryKey::Text("Rallx"),
            EntryKey::Backspace,
            EntryKey::Text("y"),
        ] {
            assert_eq!(
                p.beacons.entry_key(key, true, 64),
                Some(EntryAction::Nothing)
            );
        }
        assert_eq!(p.beacons.entry_key(EntryKey::Passed, true, 64), None);
        let Some(EntryAction::Send(text)) = p.beacons.entry_key(EntryKey::Enter, true, 64) else {
            panic!("Enter sends the text");
        };
        crate::input::send(p, Message::SetBeaconText { text }).unwrap();
        run_to(&mut players, 200, |_| {});
        for p in &players {
            assert_eq!(p.world.core().caption(id), Some("Rally"));
        }
        crate::input::send(&mut players[1], Message::RemoveBeacon).unwrap();
        run_to(&mut players, 240, |_| {});
        for p in &players {
            assert!(p.world.core().object(id).is_none(), "the beacon is gone");
        }
        let p = &mut players[1];
        p.beacons
            .follow(p.world.core(), crate::scene::selected_beacon(p), p.local);
        assert_eq!(p.beacons.entry, None);
    }

    /// Local integration (TheNetwork in the game client): two game clients' playbacks of one LAN
    /// game, each with its own seat and UDP socket on 127.0.0.x. A selection one
    /// game client sends through `input::send` reaches both worlds on the same frame, and
    /// the frames keep equal logic CRCs without a desync. A chat line from one
    /// shows on the other in the sender's color.
    #[test]
    fn two_lan_playbacks_play_in_lockstep_over_udp() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let ips = [[127, 0, 0, 5], [127, 0, 0, 6]];
        let mut players = lan_pair(vfs, ips, [-1, -1]);
        assert_eq!((players[0].local, players[1].local), (Some(1), Some(2)));
        let message = rgenerals_sim::objects::Message::CreateSelectedGroup {
            new_group: true,
            objects: vec![],
        };
        // The frame a command executes on is the sender's run-ahead at the time;
        // the run-ahead metrics may change it later.
        let mut sent = None;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while players.iter().any(|p| p.world.tick() < 300) {
            assert!(
                std::time::Instant::now() < deadline,
                "the playbacks stalled"
            );
            for player in &mut players {
                if player.world.tick() < 300 {
                    player.tick();
                }
            }
            if sent.is_none() && players[1].world.tick() == 10 {
                sent = Some(10 + players[1].network.as_ref().unwrap().peer.run_ahead());
                crate::input::send(&mut players[1], message.clone()).unwrap();
            }
        }
        let [a, b] = [&players[0], &players[1]];
        assert_eq!(a.world.logic_crc(), b.world.logic_crc());
        for p in [a, b] {
            let network = p.network.as_ref().unwrap();
            assert!(network.peer.desync().is_none());
            let given: Vec<(u32, u32)> = p
                .world
                .core()
                .messages()
                .iter()
                .map(|m| (m.tick, m.player))
                .collect();
            assert_eq!(given, [(sent.unwrap(), 2)]);
        }
        // InGameChat: slot 1 opens the line to everyone, types and sends; slot 0
        // shows `[P1] gl hf` in player 2's color.
        let mut chat = crate::netui::NetUi::default();
        chat.open(crate::netui::ChatType::Everyone);
        chat.chat_key(false, false, false, Some("gl hf "));
        let line = chat.chat_key(false, true, false, None).unwrap();
        assert!(!chat.chat_open && chat.entry.is_empty());
        let mask = chat.mask(&players[1], 1);
        assert_eq!(mask, 0b11);
        let network = players[1].network.as_mut().unwrap();
        network.peer.send_chat(line, mask);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let notices = loop {
            for player in &mut players {
                player.tick();
            }
            let notices = players[0].network.as_mut().unwrap().peer.take_notices();
            if !notices.is_empty() || std::time::Instant::now() > deadline {
                break notices;
            }
        };
        let mut ui = crate::netui::NetUi::default();
        ui.notices(&mut players[0], notices, 0);
        let shown = players[0].in_game.lines[0].clone().expect("a chat line");
        assert_eq!(shown.text, "[P1] gl hf");
        let [r, g, b] =
            crate::presentation::house(&players[0], 2).map(|v| (v * 255.0).round() as u8);
        assert_eq!(shown.color, [r, g, b, 255]);
        assert_eq!(players[0].in_game.sounds, ["GUICommunicatorIncoming"]);
    }
    /// Local integration (LanguageFilter over the stock langdata.dat, InGameChat's
    /// handleInGameSlashCommands, Diplomacy's ButtonMute, ConnectionManager's
    /// canSeeChat): `/host` answers locally and sends nothing; a stock listed word
    /// goes out starred; once P0 mutes P1 through
    /// Diplomacy, P0's chat to everyone leaves P1 out and P1's lines stay unseen.
    #[test]
    fn lan_chat_filters_words_and_mutes() {
        use crate::scene::{Action, diplomacy_hit_test, diplomacy_rows};
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let mut players = lan_pair(vfs, [[127, 0, 0, 16], [127, 0, 0, 17]], [-1, -1]);
        run_to(&mut players, 5, |_| {});
        assert_eq!(
            crate::netui::NetUi::outgoing(&mut players[1], "/HOST now"),
            None
        );
        let shown = players[1].in_game.lines[0].clone().unwrap();
        assert_eq!(shown.text, "Hosting qr2:0 thread:0");
        let filter = players[1].control_bar.language_filter.clone();
        let word = filter
            .words()
            .find(|w| w.chars().all(char::is_alphabetic))
            .unwrap();
        let line = crate::netui::NetUi::outgoing(&mut players[1], &format!("gg {word}!"));
        let stars = "*".repeat(word.chars().count());
        assert_eq!(line, Some(format!("gg {stars}!")));
        // P0 mutes P1 from the Diplomacy rows.
        let rows = diplomacy_rows(&players[0]);
        assert_eq!(rows[0].mute, None, "not for oneself");
        assert_eq!(rows[1].mute, Some((1, false)));
        let w = (players[0].control_bar.windows.iter())
            .find(|w| w.name == "Diplomacy.wnd:ButtonMute1")
            .unwrap();
        let [x0, y0, x1, y1] = w.rect.map(|v| v as f32);
        let at = [(x0 + x1) / 2.0, (y0 + y1) / 2.0];
        assert_eq!(
            diplomacy_hit_test(&players[0], at),
            Some(Action::Mute(1, true))
        );
        players[0].muted[1] = true;
        assert_eq!(diplomacy_rows(&players[0])[1].mute, Some((1, true)));
        let ui = crate::netui::NetUi::default();
        assert_eq!(ui.mask(&players[0], 0), 0b01);
        // P1's line reaches P0 but stays unseen.
        let network = players[1].network.as_mut().unwrap();
        network.peer.send_chat("hello".into(), 0b11);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let notices = loop {
            for player in &mut players {
                player.tick();
            }
            let notices = players[0].network.as_mut().unwrap().peer.take_notices();
            if !notices.is_empty() || std::time::Instant::now() > deadline {
                break notices;
            }
        };
        assert!(!notices.is_empty());
        let mut ui = crate::netui::NetUi::default();
        ui.notices(&mut players[0], notices, 0);
        assert!(players[0].in_game.lines.iter().all(Option::is_none));
        // P1 quits: P0's Diplomacy row reads GUI:PlayerGone and loses its mute.
        let alive = diplomacy_rows(&players[0])[1].status.clone();
        players[1].quit_network();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while diplomacy_rows(&players[0])[1].in_game && std::time::Instant::now() < deadline {
            players[0].tick();
        }
        let row = &diplomacy_rows(&players[0])[1];
        assert!(!row.in_game && row.mute.is_none());
        assert_ne!(row.status, alive);
        assert!(diplomacy_rows(&players[0])[0].in_game);
    }
    /// Source-derived/local integration: MSG_DO_CHEER from one LAN peer runs
    /// AIGroup::groupCheer on both: SPECIAL_CHEERING for three seconds.
    #[test]
    fn lan_cheer_sets_special_cheering_for_three_seconds() {
        use rgenerals_sim::objects::Message;
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let mut players = lan_pair(vfs, [[127, 0, 0, 18], [127, 0, 0, 19]], [-1, -1]);
        run_to(&mut players, 10, |_| {});
        let local = players[1].local.unwrap();
        let id = (players[1].world.core().objects())
            .find(|o| o.actor.player == local)
            .map(|o| o.actor.id)
            .unwrap();
        let select = Message::CreateSelectedGroup {
            new_group: true,
            objects: vec![id],
        };
        crate::input::send(&mut players[1], select).unwrap();
        run_to(&mut players, 40, |_| {});
        crate::input::send(&mut players[1], Message::DoCheer).unwrap();
        let mut until = None;
        run_to(&mut players, 120, |p| {
            until = until.or(p[0]
                .world
                .core()
                .object(id)
                .unwrap()
                .conditions
                .cheering_until);
        });
        let until = until.unwrap();
        for p in &players {
            let core = p.world.core();
            assert_eq!(
                core.object(id).unwrap().conditions.cheering_until,
                Some(until)
            );
            assert!(core.module_flags(id).contains(&"SPECIAL_CHEERING"));
        }
        run_to(&mut players, until, |_| {});
        for p in &players {
            assert!(
                !p.world
                    .core()
                    .module_flags(id)
                    .contains(&"SPECIAL_CHEERING")
            );
        }
    }
}
