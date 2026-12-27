//! Sound, speech and music as the original's AudioManager, SoundManager and
//! MilesAudioManager decide them (presentation only, docs/GAME.md#audio): event
//! definitions, AudioEventRTS copies, the request list, the playing 2-D, 3-D and stream
//! lists, limits, priorities and sample counts, loops, Attack/Decay portions, fades and
//! the microphone. `mixer` stands in for the Miles device. Nothing here feeds back into
//! the world.
use crate::mixer::{Clip, Mixer, Pcm};
use rgenerals_assets::data::{Catalog, Entry, Value};
use rgenerals_assets::vfs::VirtualFileSystem;
use std::collections::HashMap;
use std::sync::Arc;

/// `GetRegistryLanguage` of the stock English install.
const LANGUAGE: &str = "english";
/// MSEC_PER_LOGICFRAME_REAL.
const FRAME_MS: f32 = 1000.0 / 30.0;

// theSoundTypeNames bits.
pub const ST_UI: u32 = 0x1;
pub const ST_WORLD: u32 = 0x2;
pub const ST_SHROUDED: u32 = 0x4;
pub const ST_GLOBAL: u32 = 0x8;
pub const ST_VOICE: u32 = 0x10;
pub const ST_PLAYER: u32 = 0x20;
pub const ST_ALLIES: u32 = 0x40;
pub const ST_ENEMIES: u32 = 0x80;
pub const ST_EVERYONE: u32 = 0x100;
const SOUND_TYPES: [&str; 9] = [
    "UI", "WORLD", "SHROUDED", "GLOBAL", "VOICE", "PLAYER", "ALLIES", "ENEMIES", "EVERYONE",
];
// theAudioControlNames bits.
pub const AC_LOOP: u32 = 0x1;
pub const AC_RANDOM: u32 = 0x2;
pub const AC_ALL: u32 = 0x4;
pub const AC_INTERRUPT: u32 = 0x10;
const CONTROLS: [&str; 5] = ["LOOP", "RANDOM", "ALL", "POSTDELAY", "INTERRUPT"];
/// theAudioPriorityNames.
pub const AP_LOWEST: u8 = 0;
pub const AP_CRITICAL: u8 = 4;

// AudioHandleSpecialValues.
pub const AHSV_NO_SOUND: u32 = 1;
pub const AHSV_MUTED: u32 = 2;
pub const AHSV_NOT_FOR_LOCAL: u32 = 3;
pub const AHSV_STOP_THE_MUSIC: u32 = 4;
pub const AHSV_STOP_THE_MUSIC_FADE: u32 = 5;
const AHSV_FIRST_HANDLE: u32 = 6;

/// AudioType: music tracks, streamed dialog and speech, or sound effects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Music,
    Streaming,
    Effect,
}

/// One `AudioEventInfo`.
#[derive(Debug, Clone, PartialEq)]
pub struct Info {
    pub name: String,
    pub kind: Kind,
    pub filename: String,
    pub volume: f32,
    pub volume_shift: f32,
    /// `m_pitchShiftMin/Max` (1 + PitchShift / 100).
    pub pitch: [f32; 2],
    /// Delay before each play, milliseconds.
    pub delay: [f32; 2],
    pub limit: usize,
    pub loop_count: i32,
    pub priority: u8,
    pub types: u32,
    pub control: u32,
    pub sounds: Vec<String>,
    pub attack: Vec<String>,
    pub decay: Vec<String>,
    pub min_range: f32,
    pub max_range: f32,
    pub low_pass_cutoff: f32,
}
impl Info {
    fn empty(kind: Kind) -> Info {
        Info {
            name: String::new(),
            kind,
            filename: String::new(),
            volume: 0.0,
            volume_shift: 0.0,
            pitch: [1.0; 2],
            delay: [0.0; 2],
            limit: 0,
            loop_count: 0,
            priority: 0,
            types: 0,
            control: 0,
            sounds: vec![],
            attack: vec![],
            decay: vec![],
            min_range: 0.0,
            max_range: 0.0,
            low_pass_cutoff: 0.0,
        }
    }
    pub fn has_type(&self, bits: u32) -> bool {
        self.types & bits != 0
    }
    /// `initFromINI` over a copy of the default.
    fn apply(&mut self, fields: &[Entry]) {
        for e in fields {
            let real = e.value.real().or(match &e.value {
                Value::Int(i) => Some(*i as f32),
                _ => None,
            });
            let numbers = || -> Vec<f32> {
                tokens(&e.value)
                    .iter()
                    .filter_map(|t| t.parse().ok())
                    .collect()
            };
            match e.token.as_str() {
                "Filename" => self.filename = text(&e.value).unwrap_or_default().to_owned(),
                "Volume" => self.volume = real.unwrap_or(self.volume),
                "VolumeShift" => self.volume_shift = real.unwrap_or(self.volume_shift),
                "Limit" => self.limit = real.map_or(self.limit, |l| l.max(0.0) as usize),
                "LoopCount" => self.loop_count = real.map_or(self.loop_count, |l| l as i32),
                "MinRange" => self.min_range = real.unwrap_or(self.min_range),
                "MaxRange" => self.max_range = real.unwrap_or(self.max_range),
                "LowPassCutoff" => self.low_pass_cutoff = real.unwrap_or(self.low_pass_cutoff),
                "Priority" => {
                    if let Value::Index(i) = e.value {
                        self.priority = i.clamp(0, 4) as u8;
                    }
                }
                "Type" => self.types = bits(self.types, &e.value, &SOUND_TYPES),
                "Control" => self.control = bits(self.control, &e.value, &CONTROLS),
                "Sounds" => self.sounds = tokens(&e.value),
                "Attack" => self.attack = tokens(&e.value),
                "Decay" => self.decay = tokens(&e.value),
                "PitchShift" => {
                    if let [min, max, ..] = numbers()[..] {
                        self.pitch = [1.0 + min / 100.0, 1.0 + max / 100.0];
                    }
                }
                "Delay" => {
                    if let [min, max, ..] = numbers()[..] {
                        self.delay = [min, max];
                    }
                }
                _ => {}
            }
        }
    }
}

fn text(value: &Value) -> Option<&str> {
    match value {
        Value::Str(s) => Some(s),
        Value::Tokens(t) | Value::Strings(t) => t.first().map(String::as_str),
        _ => None,
    }
}
pub fn tokens(value: &Value) -> Vec<String> {
    match value {
        Value::Str(s) => s.split_whitespace().map(str::to_owned).collect(),
        Value::Tokens(t) | Value::Strings(t) | Value::Flags(t) => t.clone(),
        _ => vec![],
    }
}
/// `INI::parseBitString32`: names replace the mask; +/- names adjust it.
fn bits(old: u32, value: &Value, names: &[&str]) -> u32 {
    let list = tokens(value);
    let relative = list.iter().any(|t| t.starts_with(['+', '-']));
    let mut mask = if relative { old } else { 0 };
    for t in &list {
        let (name, clear) = match t.strip_prefix('-') {
            Some(n) => (n, true),
            None => (t.trim_start_matches('+'), false),
        };
        if let Some(i) = names.iter().position(|n| n.eq_ignore_ascii_case(name)) {
            if clear {
                mask &= !(1 << i);
            } else {
                mask |= 1 << i;
            }
        }
    }
    mask
}
pub fn last<'a>(fields: &'a [Entry], token: &str) -> Option<&'a Value> {
    fields
        .iter()
        .rev()
        .find(|e| e.token == token)
        .map(|e| &e.value)
}
/// An AudioEventRTS field's event name ("NoSound" is none).
pub fn sound(value: Option<&Value>) -> Option<String> {
    value
        .and_then(text)
        .filter(|s| !s.eq_ignore_ascii_case("NoSound"))
        .map(str::to_owned)
}

/// AudioSettings, with the option defaults applied (OptionPreferences).
#[derive(Debug, Clone)]
pub struct Settings {
    root: String,
    sounds_folder: String,
    music_folder: String,
    streaming_folder: String,
    extension: String,
    pub samples_2d: usize,
    pub samples_3d: usize,
    pub global_range: [f32; 2],
    pub fade_frames: u32,
    pub min_volume: f32,
    /// The preferred sound, 3-D sound, speech and music volumes.
    pub volumes: [f32; 4],
    pub relative: f32,
    pub defaults: [f32; 3],
    pub microphone_height: f32,
    pub microphone_percent: f32,
    pub zoom_range: [f32; 2],
    pub zoom_amount: f32,
}
impl Settings {
    fn load(catalog: &Catalog) -> Settings {
        let fields: Vec<&Entry> = catalog
            .of_kind("AudioSettings")
            .flat_map(|b| &b.fields)
            .collect();
        let value = |token: &str| {
            fields
                .iter()
                .rev()
                .find(|e| e.token == token)
                .map(|e| &e.value)
        };
        let string = |token: &str, default: &str| {
            value(token)
                .and_then(text)
                .unwrap_or(default)
                .replace('\\', "/")
        };
        let real =
            |token: &str, default: f32| value(token).and_then(Value::real).unwrap_or(default);
        let int = |token: &str, default: u32| match value(token) {
            Some(Value::Int(i)) => *i as u32,
            Some(Value::UInt(u)) => *u,
            _ => default,
        };
        // OptionPreferences::getSoundVolume/get3DSoundVolume: Relative2DVolume lowers
        // the side it favours less.
        let relative = real("Relative2DVolume", 0.0).clamp(-1.0, 1.0);
        let sound = real("DefaultSoundVolume", 0.8) * (1.0 + relative.min(0.0));
        let sound_3d = real("Default3DSoundVolume", 0.8) * (1.0 - relative.max(0.0));
        Settings {
            root: string("AudioRoot", "Data/Audio"),
            sounds_folder: string("SoundsFolder", "Sounds"),
            music_folder: string("MusicFolder", "Tracks"),
            streaming_folder: string("StreamingFolder", "Speech"),
            extension: string("SoundsExtension", "wav"),
            samples_2d: int("SampleCount2D", 4) as usize,
            samples_3d: int("SampleCount3D", 25) as usize,
            global_range: [
                int("GlobalMinRange", 5000) as f32,
                int("GlobalMaxRange", 500_000) as f32,
            ],
            fade_frames: int("TimeToFadeAudio", 60).max(1),
            min_volume: real("MinSampleVolume", 0.02),
            volumes: [
                sound,
                sound_3d,
                real("DefaultSpeechVolume", 0.7),
                real("DefaultMusicVolume", 0.55),
            ],
            relative,
            defaults: [
                real("DefaultSoundVolume", 0.8).max(real("Default3DSoundVolume", 0.8)),
                real("DefaultSpeechVolume", 0.7),
                real("DefaultMusicVolume", 0.55),
            ],
            microphone_height: real("MicrophoneDesiredHeightAboveTerrain", 50.0),
            microphone_percent: real("MicrophoneMaxPercentageBetweenGroundAndCamera", 0.333),
            zoom_range: [
                real("ZoomMinDistance", 130.0),
                real("ZoomMaxDistance", 425.0),
            ],
            zoom_amount: real("ZoomSoundVolumePercentageAmount", 0.2),
        }
    }
    /// `generateFilenamePrefix`.
    fn prefix(&self, kind: Kind, localized: bool) -> String {
        let folder = match kind {
            Kind::Music => &self.music_folder,
            Kind::Streaming => &self.streaming_folder,
            Kind::Effect => &self.sounds_folder,
        };
        match localized {
            true => format!("{}/{folder}/{LANGUAGE}/", self.root),
            false => format!("{}/{folder}/", self.root),
        }
    }
}

/// Every audio event definition with the settings.
pub struct Bank {
    pub infos: HashMap<String, Arc<Info>>,
    pub settings: Settings,
}
impl Bank {
    /// AudioManager::init's INI loads: each AudioEvent, MusicTrack and DialogEvent
    /// starts as a copy of DefaultSoundEffect, DefaultMusicTrack and DefaultDialog.
    pub fn load(catalog: &Catalog) -> Bank {
        let mut infos: HashMap<String, Arc<Info>> = HashMap::new();
        for (block, kind, default) in [
            ("AudioEvent", Kind::Effect, "DefaultSoundEffect"),
            ("MusicTrack", Kind::Music, "DefaultMusicTrack"),
            ("DialogEvent", Kind::Streaming, "DefaultDialog"),
        ] {
            let mut base = Info::empty(kind);
            for b in catalog.definitions(block, default) {
                base.apply(&b.fields);
            }
            for b in catalog.of_kind(block) {
                let name = b.name().to_owned();
                // newAudioEventInfo keeps the first definition and re-parses into it.
                let mut info = infos
                    .get(&name)
                    .map_or_else(|| base.clone(), |i| (**i).clone());
                info.name = name.clone();
                info.kind = kind;
                info.apply(&b.fields);
                infos.insert(name, Arc::new(info));
            }
        }
        Bank {
            infos,
            settings: Settings::load(catalog),
        }
    }
    pub fn info(&self, name: &str) -> Option<&Arc<Info>> {
        self.infos.get(name)
    }
}

/// Where an AudioEventRTS is (its owner type).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Owner {
    None,
    Position([f32; 3]),
    Object(u32),
    /// The Particle Cannon laser, rather than its uplink.
    Beam(u32),
    /// The owner died; the sound stays where it was.
    Dead([f32; 3]),
}
/// PortionToPlay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Portion {
    Attack,
    Sound,
    Decay,
    Done,
}

/// One `AudioEventRTS`.
#[derive(Debug, Clone)]
pub struct Event {
    pub name: String,
    info: Option<Arc<Info>>,
    pub owner: Owner,
    /// The owning object's last known position.
    last_position: [f32; 3],
    /// `m_playerIndex`, used when the owner is not an object.
    pub player: Option<u32>,
    volume: Option<f32>,
    playing_index: i32,
    pub handle: u32,
    kill: u32,
    pitch: f32,
    volume_shift: f32,
    loops: i32,
    portion: Portion,
    all_count: usize,
    delay: f32,
    file: String,
    attack: String,
    decay: String,
    pub uninterruptable: bool,
}
impl Event {
    pub fn new(name: &str) -> Event {
        Event {
            name: name.to_owned(),
            info: None,
            owner: Owner::None,
            last_position: [0.0; 3],
            player: None,
            volume: None,
            playing_index: -1,
            handle: 0,
            kill: 0,
            pitch: 1.0,
            volume_shift: 0.0,
            loops: 1,
            portion: Portion::Attack,
            all_count: 0,
            delay: 0.0,
            file: String::new(),
            attack: String::new(),
            decay: String::new(),
            uninterruptable: false,
        }
    }
    pub fn at(name: &str, position: [f32; 3]) -> Event {
        Event {
            owner: Owner::Position(position),
            ..Event::new(name)
        }
    }
    /// `setAudioEventInfo`: the event plays this (customized) info.
    pub fn with_info(mut self, info: Arc<Info>) -> Event {
        self.info = Some(info);
        self
    }
    pub fn object(name: &str, id: u32) -> Event {
        Event {
            owner: Owner::Object(id),
            ..Event::new(name)
        }
    }
    fn info(&self) -> &Info {
        self.info.as_ref().expect("event info")
    }
    /// `setVolume`: overrides the definition's volume.
    pub fn set_volume(&mut self, volume: f32) {
        self.volume = Some(volume);
    }
    /// `getVolume`: the override, else the definition's.
    pub fn volume(&self) -> f32 {
        self.volume
            .unwrap_or_else(|| self.info.as_ref().map_or(0.5, |i| i.volume))
    }
    /// `isPositionalAudio`.
    fn positional(&self) -> bool {
        self.info.as_ref().is_none_or(|i| i.has_type(ST_WORLD)) && self.owner != Owner::None
    }
    fn object_id(&self) -> Option<u32> {
        match self.owner {
            Owner::Object(id) => Some(id),
            _ => None,
        }
    }
    /// `getCurrentPosition`: an object's position, else where it died.
    fn current_position(
        &mut self,
        world: Option<&rgenerals_sim::objects::World>,
    ) -> Option<[f32; 3]> {
        match self.owner {
            Owner::None => None,
            Owner::Position(p) | Owner::Dead(p) => Some(p),
            Owner::Beam(id) => {
                if let Some(p) = world.and_then(|w| w.particle_beam_position(id)) {
                    self.last_position = p;
                } else {
                    self.owner = Owner::Dead(self.last_position);
                }
                Some(self.last_position)
            }
            Owner::Object(id) => {
                match world.and_then(|w| w.object(id)) {
                    Some(o) => self.last_position = o.position,
                    None => self.owner = Owner::Dead(self.last_position),
                }
                Some(self.last_position)
            }
        }
    }
    /// `getPlayerIndex`: the owning object's controller, else the set player.
    fn player_index(&self, world: Option<&rgenerals_sim::objects::World>) -> Option<u32> {
        match self.owner {
            Owner::Object(id) => world
                .and_then(|w| w.object(id))
                .map(|o| o.actor.player)
                .or(self.player),
            _ => self.player,
        }
    }
    /// `advanceNextPlayPortion`.
    fn advance_portion(&mut self) {
        self.portion = match self.portion {
            Portion::Attack => Portion::Sound,
            Portion::Sound => {
                if self.info().control & AC_ALL != 0 {
                    self.all_count += 1;
                }
                if self.decay.is_empty() {
                    Portion::Done
                } else {
                    Portion::Decay
                }
            }
            Portion::Decay | Portion::Done => Portion::Done,
        };
    }
    /// `decreaseLoopCount`.
    fn decrease_loops(&mut self) {
        if self.loops == 1 {
            self.loops = -1;
        } else if self.loops > 1 {
            self.loops -= 1;
        }
    }
}

/// The audio random stream (GameAudioRandomValue); never the logic streams.
struct Random(u64);
impl Random {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 32) as u32
    }
    /// An integer in `low..=high`.
    fn int(&mut self, low: i32, high: i32) -> i32 {
        if high <= low {
            return low;
        }
        low + (self.next() % (high - low + 1) as u32) as i32
    }
    fn real(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * (self.next() >> 8) as f32 / (1u32 << 24) as f32
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Channel {
    Sample,
    Sample3D,
    Stream,
}
/// What follows the voice's current clip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Next {
    /// The voice ends with its current clip.
    End,
    /// Another loop of the sound is queued.
    Loop,
    /// The next portion (sound or decay) is queued.
    Portion,
    /// A delayed loop: once the clip ends the event is requested again.
    Request,
}
/// One `PlayingAudio`.
struct Playing {
    event: Event,
    channel: Channel,
    voice: Option<u64>,
    stopped: bool,
    request_stop: bool,
    faded: u32,
    next: Next,
}

enum Request {
    Play { event: Event, check: bool },
    Stop(u32),
}

/// The microphone and who listens.
#[derive(Debug, Clone, Copy)]
pub struct Listener {
    /// The tactical view's ground look-at point and its camera, in game coordinates.
    pub ground: [f32; 3],
    pub camera: [f32; 3],
    pub local: Option<u32>,
    /// Tactical camera projection, in view coordinates.
    pub view: Option<[[f32; 4]; 5]>,
}

/// The audio device (silent without one) and the manager state.
pub struct Audio<'a> {
    pub bank: Bank,
    vfs: &'a VirtualFileSystem,
    mixer: Mixer,
    pcm: HashMap<String, Option<Arc<Pcm>>>,
    exists: HashMap<String, bool>,
    random: Random,
    requests: Vec<Request>,
    sounds: Vec<Playing>,
    sounds_3d: Vec<Playing>,
    streams: Vec<Playing>,
    fading: Vec<Playing>,
    next_handle: u32,
    /// The sound, 3-D sound, speech and music volumes (system times script).
    volumes: [f32; 4],
    /// m_sound3DVolume after the zoom adjustment.
    sound_3d: f32,
    microphone: [f32; 3],
    /// The listener's facing on the ground (`m_listenerOrientation`).
    facing: [f32; 2],
    local: Option<u32>,
    /// `shouldPlayLocally` for an inactive local player: the observer bar's looked-at
    /// player (possibly none) stands in for it.
    observed: Option<Option<u32>>,
    view: Option<[[f32; 4]; 5]>,
    preferences: [f32; 3],
    /// The scripts' sound (2-D and 3-D), speech and music volumes (`m_script*Volume`).
    script: [f32; 3],
    disallow_speech: bool,
    /// The scripts' last music request (its serial) that has been played.
    music_serial: Option<u32>,
    /// `m_adjustedVolumes`: script volume overrides by event name, newest first.
    adjusted_volumes: Vec<(String, f32)>,
    /// The playing movie sound track's voice.
    movie: Option<u64>,
}

impl<'a> Audio<'a> {
    pub fn new(vfs: &'a VirtualFileSystem, bank: Bank, output: bool) -> Self {
        let volumes = bank.settings.volumes;
        let preferences = bank.settings.defaults;
        Audio {
            vfs,
            mixer: if output {
                Mixer::open()
            } else {
                Mixer::headless()
            },
            pcm: HashMap::new(),
            exists: HashMap::new(),
            random: Random(0x9E37_79B9_7F4A_7C15),
            requests: vec![],
            sounds: vec![],
            sounds_3d: vec![],
            streams: vec![],
            fading: vec![],
            next_handle: AHSV_FIRST_HANDLE,
            sound_3d: volumes[1],
            volumes,
            microphone: [0.0; 3],
            facing: [0.0, 1.0],
            local: None,
            observed: None,
            view: None,
            preferences,
            script: [1.0; 3],
            disallow_speech: false,
            music_serial: None,
            adjusted_volumes: vec![],
            movie: None,
            bank,
        }
    }
    /// BinkVideoPlayer::createStream's `BinkSetVolume`: a movie's sound track plays at
    /// 80% of the speech volume, plus one percent (never silent).
    pub fn play_movie(&mut self, pcm: Pcm) {
        self.stop_movie();
        let gain = ((self.volumes[2] * 0.8 * 100.0) as i32 + 1) as f32 / 100.0;
        self.movie = Some(self.mixer.start(Clip::Pcm(Arc::new(pcm)), [gain; 2], 1.0));
    }
    /// The file system the sounds (and script movies) load from.
    pub fn vfs(&self) -> &'a VirtualFileSystem {
        self.vfs
    }
    pub fn stop_movie(&mut self) {
        if let Some(id) = self.movie.take() {
            self.mixer.stop(id);
        }
    }
    pub fn preferences(&self) -> [f32; 3] {
        self.preferences
    }
    /// OptionsMenu apply: one SFX slider preserves Relative2DVolume's balance.
    pub fn set_preferences(&mut self, values: [f32; 3]) {
        self.preferences = values.map(|v| {
            if v.is_finite() {
                v.clamp(0.0, 1.0)
            } else {
                0.0
            }
        });
        self.apply_volumes();
    }
    /// `AudioManager::setVolume` without AudioAffect_SystemSetting: the scripts'
    /// volumes (None: 1, as `AudioManager::reset` leaves them).
    pub fn set_script_volumes(&mut self, volumes: [Option<f32>; 3]) {
        let script = volumes.map(|v| v.unwrap_or(1.0));
        if script != self.script {
            self.script = script;
            self.apply_volumes();
        }
    }
    /// Each final volume is the system (preference) volume times the script's.
    fn apply_volumes(&mut self) {
        let [sound, voice, music] = self.preferences;
        let [script_sound, script_voice, script_music] = self.script;
        let relative = self.bank.settings.relative;
        self.volumes = [
            sound * (1.0 + relative.min(0.0)) * script_sound,
            sound * (1.0 - relative.max(0.0)) * script_sound,
            voice * script_voice,
            music * script_music,
        ];
    }
    fn off_screen(&self, pos: [f32; 3]) -> bool {
        let Some([eye, right, up, forward, projection]) = self.view else {
            return false;
        };
        let point = [pos[0], pos[2], pos[1]];
        let dot = |v: [f32; 4]| (0..3).map(|i| (point[i] - eye[i]) * v[i]).sum::<f32>();
        let z = dot(forward);
        z <= projection[2]
            || (dot(right) * projection[0]).abs() > z
            || (dot(up) * projection[1]).abs() > z
    }
    fn exists(&mut self, path: &str) -> bool {
        let vfs = self.vfs;
        *self
            .exists
            .entry(path.to_owned())
            .or_insert_with(|| vfs.source(path).is_ok())
    }
    /// `adjustForLocalization`: the localized file when it exists.
    fn localize(&mut self, kind: Kind, path: String) -> String {
        let s = &self.bank.settings;
        let generic = s.prefix(kind, false);
        let Some(name) = path.strip_prefix(&generic) else {
            return path;
        };
        let localized = format!("{}{name}", s.prefix(kind, true));
        if self.exists(&localized) {
            localized
        } else {
            path
        }
    }
    fn sound_path(&mut self, kind: Kind, sound: &str) -> String {
        let s = &self.bank.settings;
        let path = match kind {
            Kind::Effect => format!("{}{sound}.{}", s.prefix(kind, false), s.extension),
            _ => format!("{}{sound}", s.prefix(kind, false)),
        };
        self.localize(kind, path)
    }
    /// `generateFilename`: RANDOM picks a sound other than the last when it can,
    /// otherwise the sounds play in turn; each choice draws a new delay.
    fn generate_filename(&mut self, e: &mut Event) {
        let info = e.info.clone().expect("event info");
        if matches!(info.kind, Kind::Music | Kind::Streaming) {
            e.file = self.sound_path(info.kind, &info.filename);
            return;
        }
        if info.sounds.is_empty() {
            e.file.clear();
            return;
        }
        let n = info.sounds.len() as i32;
        let which = if info.control & AC_RANDOM != 0 {
            let mut which = self.random.int(0, n - 1);
            if which == e.playing_index && n > 2 {
                which = (which + 1) % n;
            }
            e.playing_index = which;
            which
        } else {
            e.playing_index += 1;
            e.playing_index % n
        };
        e.file = self.sound_path(info.kind, &info.sounds[which as usize]);
        e.delay = self.random.real(info.delay[0], info.delay[1]);
    }
    /// `generatePlayInfo`.
    fn generate_play_info(&mut self, e: &mut Event) {
        let info = e.info.clone().expect("event info");
        e.pitch = self.random.real(info.pitch[0], info.pitch[1]);
        e.volume_shift = self.random.real(1.0 + info.volume_shift, 1.0);
        e.loops = info.loop_count;
        e.portion = Portion::Attack;
        e.attack.clear();
        if !info.attack.is_empty() {
            let i = self.random.int(0, info.attack.len() as i32 - 1);
            e.attack = self.sound_path(info.kind, &info.attack[i as usize]);
        } else {
            e.portion = Portion::Sound;
        }
        e.decay.clear();
        if !info.decay.is_empty() {
            let i = self.random.int(0, info.decay.len() as i32 - 1);
            e.decay = self.sound_path(info.kind, &info.decay[i as usize]);
        }
    }
    /// `AudioManager::shouldPlayLocally`.
    fn plays_locally(&self, e: &Event, world: Option<&rgenerals_sim::objects::World>) -> bool {
        let info = e.info();
        if info.kind == Kind::Music {
            return true;
        }
        if !info.has_type(ST_PLAYER | ST_ALLIES | ST_ENEMIES | ST_EVERYONE) {
            return true;
        }
        if info.has_type(ST_EVERYONE) {
            return true;
        }
        let Some(owner) = e.player_index(world) else {
            return info.has_type(ST_PLAYER) && info.has_type(ST_UI);
        };
        let Some(local) = self.observed.unwrap_or(self.local) else {
            return false;
        };
        if info.has_type(ST_PLAYER) {
            return owner == local;
        }
        use rgenerals_sim::players::Relationship;
        let relation = match world.and_then(|w| w.players()) {
            Some(r) => r.relationship(owner, local),
            None if owner == local => Some(Relationship::Allies),
            None => Some(Relationship::Enemies),
        };
        if info.has_type(ST_ALLIES) {
            return owner != local && relation == Some(Relationship::Allies);
        }
        info.has_type(ST_ENEMIES) && relation == Some(Relationship::Enemies)
    }
    /// `AudioManager::addAudioEvent`: the copy that plays, its handle, or why not.
    pub fn add(&mut self, event: &mut Event, world: &rgenerals_sim::objects::World) -> u32 {
        self.add_to(event, Some(world))
    }
    /// `addAudioEvent` without a game (the shell's interface sounds and music).
    pub fn add_to(
        &mut self,
        event: &mut Event,
        world: Option<&rgenerals_sim::objects::World>,
    ) -> u32 {
        if event.name.is_empty() || event.name == "NoSound" {
            return AHSV_NO_SOUND;
        }
        if event.info.as_ref().is_none_or(|i| i.name != event.name) {
            event.info = self.bank.info(&event.name).cloned();
        }
        let Some(info) = event.info.clone() else {
            return 0;
        };
        if info.kind == Kind::Streaming && self.disallow_speech {
            return AHSV_NO_SOUND;
        }
        let mut e = event.clone();
        e.handle = self.next_handle;
        self.next_handle += 1;
        if let Owner::Object(id) = e.owner {
            e.last_position = world
                .and_then(|w| w.object(id))
                .map_or([0.0; 3], |o| o.position);
        }
        self.generate_filename(&mut e);
        event.playing_index = e.playing_index;
        self.generate_play_info(&mut e);
        if let Some((_, v)) = self.adjusted_volumes.iter().find(|(n, _)| *n == e.name) {
            e.volume = Some(*v);
        }
        if !e.uninterruptable && !self.plays_locally(&e, world) {
            return AHSV_NOT_FOR_LOCAL;
        }
        if e.volume() < self.bank.settings.min_volume {
            return AHSV_MUTED;
        }
        let handle = e.handle;
        if info.kind == Kind::Effect {
            // SoundManager::addAudioEvent.
            if !self.can_play_now(&mut e, world) {
                return handle;
            }
        }
        self.requests.push(Request::Play {
            event: e,
            check: false,
        });
        handle
    }
    /// `ThePlayerList->getLocalPlayer()` for the sounds added before the next update.
    /// `getListenerPosition`: the microphone.
    pub fn listener_position(&self) -> [f32; 3] {
        self.microphone
    }
    pub fn set_local(&mut self, local: Option<u32>) {
        self.local = local;
    }
    /// The observer bar's looked-at player while the local player is inactive.
    pub fn set_observed(&mut self, observed: Option<Option<u32>>) {
        self.observed = observed;
    }
    /// GameClientRandomValue (the client's stream, here the audio one).
    pub fn random_int(&mut self, low: i32, high: i32) -> i32 {
        self.random.int(low, high)
    }
    /// `AudioManager::removeAudioEvent`.
    pub fn remove(&mut self, handle: u32) {
        if handle == AHSV_STOP_THE_MUSIC || handle == AHSV_STOP_THE_MUSIC_FADE {
            self.requests.push(Request::Stop(handle));
            return;
        }
        if handle >= AHSV_FIRST_HANDLE {
            self.requests.push(Request::Stop(handle));
        }
    }
    /// `removePlayingAudio(name)`, or `removeAllDisabledAudio` (None): playing
    /// events of the name, or with a volume of 0, stop.
    pub fn remove_matching(&mut self, name: Option<&str>) {
        let handles: Vec<u32> = (self.sounds.iter())
            .chain(&self.sounds_3d)
            .chain(&self.streams)
            .filter(|p| match name {
                Some(name) => p.event.name == name,
                None => p.event.volume() == 0.0,
            })
            .map(|p| p.event.handle)
            .collect();
        for handle in handles {
            self.requests.push(Request::Stop(handle));
        }
    }
    /// `isCurrentlyPlaying`: playing, or requested.
    pub fn is_playing(&self, handle: u32) -> bool {
        self.sounds
            .iter()
            .chain(&self.sounds_3d)
            .chain(&self.streams)
            .any(|p| p.event.handle == handle)
            || self.requests.iter().any(|r| match r {
                Request::Play { event, .. } => event.handle == handle,
                Request::Stop(_) => false,
            })
    }
    fn list(&self, positional: bool) -> &Vec<Playing> {
        if positional {
            &self.sounds_3d
        } else {
            &self.sounds
        }
    }
    /// `SoundManager::canPlayNow`.
    fn can_play_now(
        &mut self,
        e: &mut Event,
        world: Option<&rgenerals_sim::objects::World>,
    ) -> bool {
        let info = e.info.clone().expect("event info");
        if e.positional()
            && !info.has_type(ST_GLOBAL)
            && info.priority != AP_CRITICAL
            && let Some(p) = e.current_position(world)
        {
            if distance(self.microphone, p) >= info.max_range {
                return false;
            }
            if info.has_type(ST_SHROUDED)
                && let Some(local) = self.local
                && world
                    .and_then(|w| w.shroud_status(local, [p[0], p[1]]))
                    .is_some_and(|s| s != rgenerals_sim::shroud::Status::Clear)
            {
                return false;
            }
        }
        let interrupt = info.control & AC_INTERRUPT != 0;
        // violatesVoice: a VOICE sound for an object already speaking.
        if info.has_type(ST_VOICE)
            && let Some(id) = e.object_id()
            && self
                .sounds
                .iter()
                .chain(&self.sounds_3d)
                .any(|p| p.event.object_id() == Some(id) && p.event.info().has_type(ST_VOICE))
        {
            return interrupt;
        }
        if self.violates_limit(e) {
            return false;
        } else if interrupt {
            return true;
        }
        let positional = e.positional();
        let (count, max) = match positional {
            true => (self.sounds_3d.len(), self.bank.settings.samples_3d),
            false => (self.sounds.len(), self.bank.settings.samples_2d),
        };
        if count < max {
            return true;
        }
        // isPlayingLowerPriority.
        info.priority != AP_LOWEST
            && self
                .list(positional)
                .iter()
                .any(|p| p.event.info().priority < info.priority)
    }
    /// `doesViolateLimit`: at the Limit the oldest instance is the one to replace.
    fn violates_limit(&self, e: &mut Event) -> bool {
        let limit = e.info().limit;
        if limit == 0 {
            return false;
        }
        let mut total = 0;
        for p in self.list(e.positional()) {
            if p.event.name == e.name {
                if total == 0 {
                    e.kill = p.event.handle;
                }
                total += 1;
            }
        }
        let requested = self
            .requests
            .iter()
            .filter(|r| matches!(r, Request::Play { event, .. } if event.name == e.name))
            .count();
        total += requested;
        if e.info().control & AC_INTERRUPT != 0 && requested < limit {
            if total < limit {
                e.kill = 0;
            }
            return false;
        }
        if total < limit {
            e.kill = 0;
            return false;
        }
        true
    }
    /// The file bytes, decoded and cached.
    fn pcm(&mut self, path: &str) -> Option<Arc<Pcm>> {
        if let Some(p) = self.pcm.get(path) {
            return p.clone();
        }
        let pcm = self
            .vfs
            .read(path)
            .ok()
            .and_then(|b| Pcm::decode(b.into()))
            .map(Arc::new);
        self.pcm.insert(path.to_owned(), pcm.clone());
        pcm
    }
    /// The file of the event's next portion.
    fn portion_file(e: &Event) -> &str {
        match e.portion {
            Portion::Attack => &e.attack,
            Portion::Decay => &e.decay,
            _ => &e.file,
        }
    }
    /// The left/right volume of a playing event this frame.
    fn gains(
        &mut self,
        p: &mut Playing,
        world: Option<&rgenerals_sim::objects::World>,
    ) -> [f32; 2] {
        let e = &mut p.event;
        let mut volume = e.volume() * e.volume_shift;
        let pan = match p.channel {
            Channel::Sample => {
                volume *= self.volumes[0];
                0.0
            }
            Channel::Stream => {
                volume *= match e.info().kind {
                    Kind::Music => self.volumes[3],
                    _ => self.volumes[2],
                };
                0.0
            }
            Channel::Sample3D => {
                volume *= self.sound_3d;
                let Some(pos) = e.current_position(world) else {
                    return [0.0; 2];
                };
                let info = e.info();
                let [min, max] = match info.has_type(ST_GLOBAL) {
                    true => self.bank.settings.global_range,
                    false => [info.min_range, info.max_range],
                };
                // The 3-D provider's rolloff: full volume inside MinRange, then
                // MinRange / distance, silent from MaxRange.
                let d = distance(self.microphone, pos);
                if d > min && min > 0.0 {
                    volume *= min / d;
                }
                if d >= max {
                    volume = 0.0;
                }
                let (dx, dy) = (pos[0] - self.microphone[0], pos[1] - self.microphone[1]);
                let length = (dx * dx + dy * dy).sqrt();
                if length > 1.0 {
                    // Positive toward the listener's right.
                    (dx * self.facing[1] - dy * self.facing[0]) / length
                } else {
                    0.0
                }
            }
        };
        if p.faded > 0 {
            volume *= 1.0 - p.faded as f32 / self.bank.settings.fade_frames as f32;
        }
        [volume * (1.0 - pan).min(1.0), volume * (1.0 + pan).min(1.0)]
    }
    /// Start the event's current portion on a voice.
    fn start(&mut self, p: &mut Playing, world: Option<&rgenerals_sim::objects::World>) -> bool {
        let path = Self::portion_file(&p.event).to_owned();
        let clip = match p.channel {
            Channel::Stream => self
                .vfs
                .read(&path)
                .ok()
                .and_then(|b| Clip::stream(b.into())),
            _ => self.pcm(&path).map(Clip::Pcm),
        };
        let Some(clip) = clip else {
            return false;
        };
        let gain = self.gains(p, world);
        let pitch = if p.channel == Channel::Stream {
            1.0
        } else {
            p.event.pitch
        };
        p.voice = Some(self.mixer.start(clip, gain, pitch));
        // Miles initFilters3D: only at sample start, and only off screen.
        if p.channel == Channel::Sample3D
            && p.event.info().low_pass_cutoff > 0.0
            && p.event
                .current_position(world)
                .is_some_and(|pos| self.off_screen(pos))
            && let Some(voice) = p.voice
        {
            self.mixer
                .set_low_pass(voice, p.event.info().low_pass_cutoff);
        }
        self.queue_next(p);
        true
    }
    /// `notifyOfAudioCompletion` for the clip now playing, decided when it starts so
    /// the next one follows without a gap: another loop (`startNextLoop`), the next
    /// portion, the music stream again, or the end.
    fn queue_next(&mut self, p: &mut Playing) {
        let Some(voice) = p.voice else {
            return;
        };
        let e = &mut p.event;
        p.next = Next::End;
        if p.channel == Channel::Stream {
            if e.info().kind == Kind::Music
                && let Ok(bytes) = self.vfs.read(&e.file)
                && let Some(clip) = Clip::stream(bytes.into())
            {
                // playStream: the music loops forever.
                self.mixer.append(voice, clip);
                p.next = Next::Loop;
            }
            return;
        }
        if e.info().control & AC_LOOP != 0 {
            if e.portion == Portion::Attack {
                e.portion = Portion::Sound;
            }
            if e.portion == Portion::Sound {
                e.decrease_loops();
                if !p.request_stop && e.loops >= 0 {
                    let mut e2 = e.clone();
                    self.generate_filename(&mut e2);
                    *e = e2;
                    if e.delay > FRAME_MS {
                        p.next = Next::Request;
                        return;
                    }
                    if let Some(clip) = self.pcm(&e.file.clone()) {
                        self.mixer.append(voice, Clip::Pcm(clip));
                        p.next = Next::Loop;
                        return;
                    }
                }
            }
        }
        e.advance_portion();
        if e.portion != Portion::Done
            && let Some(clip) = self.pcm(Self::portion_file(e))
        {
            self.mixer.append(voice, Clip::Pcm(clip));
            p.next = Next::Portion;
        }
    }
    /// `playAudioEvent`.
    fn play_event(&mut self, mut e: Event, world: Option<&rgenerals_sim::objects::World>) {
        let info = e.info.clone().expect("event info");
        let kill = e.kill;
        match info.kind {
            Kind::Music | Kind::Streaming => {
                if info.kind == Kind::Streaming && e.uninterruptable {
                    // stopAllSpeech.
                    let (speech, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.streams)
                        .into_iter()
                        .partition(|p| p.event.info().kind == Kind::Streaming);
                    self.streams = rest;
                    for p in speech {
                        self.release(p);
                    }
                }
                let mut replaced = false;
                if kill != 0
                    && let Some(i) = self.streams.iter().position(|p| p.event.handle == kill)
                {
                    let old = self.streams.remove(i);
                    self.release(old);
                    replaced = true;
                }
                if kill != 0 && !replaced {
                    return;
                }
                e.portion = Portion::Sound;
                let mut p = Playing {
                    event: e,
                    channel: Channel::Stream,
                    voice: None,
                    stopped: false,
                    request_stop: false,
                    faded: 0,
                    next: Next::End,
                };
                if self.start(&mut p, world) {
                    if info.kind == Kind::Streaming && p.event.uninterruptable {
                        self.disallow_speech = true;
                    }
                    self.streams.push(p);
                }
            }
            Kind::Effect => {
                let positional = e.positional();
                let mut replaced = false;
                if kill != 0 {
                    let list = if positional {
                        &mut self.sounds_3d
                    } else {
                        &mut self.sounds
                    };
                    if let Some(i) = list.iter().position(|p| p.event.handle == kill) {
                        let old = list.remove(i);
                        self.release(old);
                        replaced = true;
                    }
                }
                if kill != 0 && !replaced {
                    return;
                }
                let (count, max) = match positional {
                    true => (self.sounds_3d.len(), self.bank.settings.samples_3d),
                    false => (self.sounds.len(), self.bank.settings.samples_2d),
                };
                // getFirst2DSample/getFirst3DSample, else the lowest priority's.
                if count >= max && !self.kill_lowest_priority(&e) {
                    return;
                }
                let channel = if positional {
                    Channel::Sample3D
                } else {
                    Channel::Sample
                };
                let mut p = Playing {
                    event: e,
                    channel,
                    voice: None,
                    stopped: false,
                    request_stop: false,
                    faded: 0,
                    next: Next::End,
                };
                // playSample3D needs a position.
                if positional && p.event.current_position(world).is_none() {
                    return;
                }
                if self.start(&mut p, world) {
                    if positional {
                        self.sounds_3d.push(p);
                    } else {
                        self.sounds.push(p);
                    }
                }
            }
        }
    }
    /// `killLowestPrioritySoundImmediately`.
    fn kill_lowest_priority(&mut self, e: &Event) -> bool {
        let priority = e.info().priority;
        if priority == AP_LOWEST {
            return false;
        }
        let list = if e.positional() {
            &mut self.sounds_3d
        } else {
            &mut self.sounds
        };
        let mut lowest: Option<(usize, u8)> = None;
        for (i, p) in list.iter().enumerate() {
            let q = p.event.info().priority;
            if q < priority && lowest.is_none_or(|(_, l)| l > q) {
                lowest = Some((i, q));
                if q == AP_LOWEST {
                    break;
                }
            }
        }
        let Some((i, _)) = lowest else {
            return false;
        };
        let p = list.remove(i);
        self.release(p);
        true
    }
    fn release(&mut self, p: Playing) {
        if let Some(v) = p.voice {
            self.mixer.stop(v);
        }
        if p.event.info().kind == Kind::Streaming && p.event.uninterruptable {
            self.disallow_speech = false;
        }
    }
    /// `pauseAudio` / `resumeAudio(AudioAffect_Sound)`: the playing 2-D samples
    /// stop where they are, or go on.
    pub fn suspend_sounds(&mut self, suspend: bool) {
        for p in &self.sounds {
            if let Some(v) = p.voice {
                self.mixer.set_paused(v, suspend);
            }
        }
    }
    /// `pauseAudio` / `resumeAudio`: the playing 2-D and 3-D samples and the speech
    /// streams stop where they are or go on, and the music with them when `music`.
    pub fn pause(&mut self, paused: bool, music: bool) {
        let streams = (self.streams.iter()).filter(|p| music || p.event.info().kind != Kind::Music);
        for p in self.sounds.iter().chain(&self.sounds_3d).chain(streams) {
            if let Some(v) = p.voice {
                self.mixer.set_paused(v, paused);
            }
        }
    }
    /// `stopAudioEvent`.
    fn stop_event(&mut self, handle: u32) {
        if handle == AHSV_STOP_THE_MUSIC || handle == AHSV_STOP_THE_MUSIC_FADE {
            if let Some(i) = self
                .streams
                .iter()
                .position(|p| p.event.info().kind == Kind::Music)
            {
                let p = self.streams.remove(i);
                if handle == AHSV_STOP_THE_MUSIC_FADE {
                    self.fading.push(p);
                } else {
                    self.release(p);
                }
            }
            return;
        }
        if let Some(p) = self.streams.iter_mut().find(|p| p.event.handle == handle) {
            p.request_stop = true;
            p.stopped = true;
            return;
        }
        for list in [Channel::Sample, Channel::Sample3D] {
            let sounds = match list {
                Channel::Sample => &mut self.sounds,
                _ => &mut self.sounds_3d,
            };
            if let Some(i) = sounds.iter().position(|p| p.event.handle == handle) {
                let mut p = sounds.remove(i);
                self.request_stop(&mut p);
                match list {
                    Channel::Sample => self.sounds.insert(i, p),
                    _ => self.sounds_3d.insert(i, p),
                }
                return;
            }
        }
    }
    /// A sample's `m_requestStop`: startNextLoop declines, so the playing clip
    /// finishes and the decay follows if there is one.
    fn request_stop(&mut self, p: &mut Playing) {
        p.request_stop = true;
        if !matches!(p.next, Next::Loop | Next::Request) {
            return;
        }
        if let Some(v) = p.voice {
            self.mixer.clear_queue(v);
        }
        p.next = Next::End;
        p.event.advance_portion();
        if p.event.portion == Portion::Decay
            && let (Some(v), Some(clip)) = (p.voice, self.pcm(&p.event.decay.clone()))
        {
            self.mixer.append(v, Clip::Pcm(clip));
            p.next = Next::Portion;
        }
    }
    /// `AudioManager::update` with MilesAudioManager's: the microphone and zoom volume,
    /// then the requests, the playing lists and the fades. Called once per frame.
    pub fn update(&mut self, world: &rgenerals_sim::objects::World, listener: &Listener) {
        self.update_with(Some(world), listener);
    }
    /// `update` without a game: the shell's sounds.
    pub fn update_with(
        &mut self,
        world: Option<&rgenerals_sim::objects::World>,
        listener: &Listener,
    ) {
        self.local = listener.local;
        self.listen(listener);
        // processRequestList.
        let requests = std::mem::take(&mut self.requests);
        let mut later = vec![];
        for r in requests {
            match r {
                Request::Play { mut event, check } => {
                    // shouldProcessRequestThisFrame / adjustRequest.
                    if event.delay >= FRAME_MS {
                        event.delay -= FRAME_MS;
                        later.push(Request::Play { event, check: true });
                        continue;
                    }
                    let effect = event.info().kind == Kind::Effect;
                    if !check || !effect || self.can_play_now(&mut event, world) {
                        self.play_event(event, world);
                    }
                }
                Request::Stop(handle) => self.stop_event(handle),
            }
        }
        later.append(&mut self.requests);
        self.requests = later;
        self.process_playing(world);
        self.process_fading(world);
    }
    /// `AudioManager::update`'s microphone: from the ground look-at point toward the
    /// camera, to the desired height or the maximum fraction of the way; and the zoom
    /// volume of 3-D sounds (`set3DVolumeAdjustment`).
    fn listen(&mut self, l: &Listener) {
        self.view = l.view;
        let s = &self.bank.settings;
        let to_camera = [0, 1, 2].map(|i| l.camera[i] - l.ground[i]);
        let scale = if l.camera[2] <= s.microphone_height || to_camera[2] <= 0.0 {
            s.microphone_percent
        } else {
            s.microphone_percent.min(s.microphone_height / to_camera[2])
        };
        self.microphone = [0, 1, 2].map(|i| l.ground[i] + to_camera[i] * scale);
        let (fx, fy) = (-to_camera[0], -to_camera[1]);
        let length = (fx * fx + fy * fy).sqrt();
        if length > 0.0 {
            self.facing = [fx / length, fy / length];
        }
        let mut zoom = 1.0 - s.zoom_amount;
        if s.zoom_amount > 0.0 {
            let d = distance(l.camera, self.microphone);
            let [min, max] = s.zoom_range;
            if d < min {
                zoom = 1.0;
            } else if d < max {
                zoom = 1.0 - (d - min) / (max - min) * s.zoom_amount;
            }
        }
        self.sound_3d = (zoom * self.volumes[1]).clamp(0.0, 1.0);
    }
    /// `processPlayingList` with the end-of-sample callbacks.
    fn process_playing(&mut self, world: Option<&rgenerals_sim::objects::World>) {
        for channel in [Channel::Sample, Channel::Sample3D, Channel::Stream] {
            let list = std::mem::take(match channel {
                Channel::Sample => &mut self.sounds,
                Channel::Sample3D => &mut self.sounds_3d,
                Channel::Stream => &mut self.streams,
            });
            let mut kept = vec![];
            for mut p in list {
                self.ended_portions(&mut p);
                if p.stopped {
                    if p.next == Next::Request && !p.request_stop {
                        // The delayed loop asks to play again (m_cleanupAudioEventRTS
                        // false): its handle stays alive in the request list.
                        let mut event = p.event.clone();
                        event.kill = 0;
                        self.requests.push(Request::Play { event, check: true });
                        if let Some(v) = p.voice {
                            self.mixer.stop(v);
                        }
                        continue;
                    }
                    self.release(p);
                    continue;
                }
                if channel == Channel::Sample3D {
                    p.event.current_position(world);
                    if matches!(p.event.owner, Owner::Dead(_)) && !p.request_stop {
                        // The owner is gone: stop (isDead).
                        self.request_stop(&mut p);
                        kept.push(p);
                        continue;
                    }
                    let gain = self.gains(&mut p, world);
                    let info = p.event.info();
                    let anyway = info.has_type(ST_GLOBAL) || info.priority == AP_CRITICAL;
                    // The original divides by the 2-D volume before comparing.
                    let consider = gain[0].max(gain[1])
                        / if self.sound_3d > 0.0 {
                            self.volumes[0]
                        } else {
                            1.0
                        };
                    if consider < self.bank.settings.min_volume && !anyway {
                        self.release(p);
                        continue;
                    }
                    if let Some(v) = p.voice {
                        self.mixer.set_gain(v, gain);
                    }
                } else if let Some(v) = p.voice {
                    let gain = self.gains(&mut p, world);
                    self.mixer.set_gain(v, gain);
                }
                kept.push(p);
            }
            match channel {
                Channel::Sample => self.sounds = kept,
                Channel::Sample3D => self.sounds_3d = kept,
                Channel::Stream => self.streams = kept,
            }
        }
    }
    /// The voice moved on to its queued clip, or ended.
    fn ended_portions(&mut self, p: &mut Playing) {
        let Some(v) = p.voice else {
            p.stopped = true;
            return;
        };
        match self.mixer.pending(v) {
            None => p.stopped = true,
            // The queued clip is playing: decide the one after it.
            Some(0) if matches!(p.next, Next::Loop | Next::Portion) => self.queue_next(p),
            _ => {}
        }
    }
    /// `processFadingList`.
    fn process_fading(&mut self, world: Option<&rgenerals_sim::objects::World>) {
        let frames = self.bank.settings.fade_frames;
        let fading = std::mem::take(&mut self.fading);
        for mut p in fading {
            if p.faded >= frames {
                self.release(p);
                continue;
            }
            p.faded += 1;
            let gain = self.gains(&mut p, world);
            if let Some(v) = p.voice {
                self.mixer.set_gain(v, gain);
            }
            self.fading.push(p);
        }
    }
    /// The music the scripts requested (doMusicTrackChange): stop the playing track,
    /// fading it out when asked, and play the new one.
    pub fn music(&mut self, world: &rgenerals_sim::objects::World) {
        let Some(m) = world.script_engine().and_then(|e| e.music.clone()) else {
            return;
        };
        if self.music_serial == Some(m.serial) {
            return;
        }
        self.music_serial = Some(m.serial);
        self.remove(if m.fade_out {
            AHSV_STOP_THE_MUSIC_FADE
        } else {
            AHSV_STOP_THE_MUSIC
        });
        let mut event = Event::new(&m.track);
        event.player = self.local;
        self.add(&mut event, world);
    }
    /// Release every voice and request (a restarted game).
    pub fn reset(&mut self) {
        self.requests.clear();
        let lists = [
            std::mem::take(&mut self.sounds),
            std::mem::take(&mut self.sounds_3d),
            std::mem::take(&mut self.streams),
            std::mem::take(&mut self.fading),
        ];
        for p in lists.into_iter().flatten() {
            self.release(p);
        }
        self.music_serial = None;
        self.adjusted_volumes.clear();
        self.set_script_volumes([None; 3]);
    }
    /// `AudioManager::setAudioEventVolumeOverride`: playing events of the name take
    /// the volume at once and later ones on adding; -1 restores the definition's, an
    /// empty name restores every event.
    pub fn set_volume_override(&mut self, name: &str, volume: f32) {
        if name.is_empty() {
            self.adjusted_volumes.clear();
            return;
        }
        if volume != -1.0 {
            // adjustVolumeOfPlayingAudio: the gains follow next update.
            let lists = [&mut self.sounds, &mut self.sounds_3d, &mut self.streams];
            for p in lists.into_iter().flatten() {
                if p.event.name == name {
                    p.event.volume = Some(volume);
                }
            }
        }
        match self.adjusted_volumes.iter().position(|(n, _)| n == name) {
            Some(i) if volume == -1.0 => {
                self.adjusted_volumes.remove(i);
            }
            Some(i) => self.adjusted_volumes[i].1 = volume,
            None if volume != -1.0 => self.adjusted_volumes.insert(0, (name.into(), volume)),
            None => {}
        }
    }
    /// The playing music track's name (`getMusicTrackName`).
    #[cfg(test)]
    pub fn music_track(&self) -> Option<&str> {
        self.requests
            .iter()
            .find_map(|r| match r {
                Request::Play { event, .. } if event.info().kind == Kind::Music => {
                    Some(event.name.as_str())
                }
                _ => None,
            })
            .or_else(|| {
                self.streams
                    .iter()
                    .find(|p| p.event.info().kind == Kind::Music)
                    .map(|p| p.event.name.as_str())
            })
    }
    /// The 2-D, 3-D and stream counts playing, and the requests.
    #[cfg(test)]
    pub fn counts(&self) -> [usize; 4] {
        [
            self.sounds.len(),
            self.sounds_3d.len(),
            self.streams.len(),
            self.requests.len(),
        ]
    }
    /// The names playing on 2-D samples.
    #[cfg(test)]
    pub fn playing_2d(&self) -> Vec<&str> {
        self.sounds.iter().map(|p| p.event.name.as_str()).collect()
    }
}

fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn info(name: &str, types: u32, control: u32, priority: u8, limit: usize) -> Arc<Info> {
        Arc::new(Info {
            name: name.into(),
            volume: 1.0,
            limit,
            priority,
            types,
            control,
            sounds: vec!["tone".into()],
            min_range: 100.0,
            max_range: 800.0,
            ..Info::empty(Kind::Effect)
        })
    }
    fn audio(vfs: &VirtualFileSystem, infos: Vec<Arc<Info>>) -> Audio<'_> {
        let bank = Bank {
            infos: infos.into_iter().map(|i| (i.name.clone(), i)).collect(),
            settings: Settings::load(&Catalog::empty()),
        };
        toned(vfs, bank)
    }
    /// A silent manager whose every effect file is a 100-frame tone.
    pub(crate) fn toned(vfs: &VirtualFileSystem, bank: Bank) -> Audio<'_> {
        let mut audio = Audio::new(vfs, bank, false);
        let tone = Pcm {
            rate: crate::mixer::RATE,
            channels: 1,
            samples: vec![0.5; 100],
        };
        let path = "Data/Audio/Sounds/tone.wav".to_owned();
        audio.pcm.insert(path, Some(Arc::new(tone)));
        audio
    }
    pub(crate) fn render(audio: &Audio, frames: usize) {
        audio.mixer.render(&mut vec![0.0; frames * 2]);
    }

    /// Source-derived OptionsMenu balance and live channel gains; synthetic tones.
    #[test]
    fn volume_preferences_scale_live_channels() {
        let vfs = VirtualFileSystem::empty();
        let player = crate::playback::tests::playback();
        let world = player.world.core();
        let mut audio = audio(&vfs, vec![info("UI", ST_UI, AC_LOOP, 2, 0)]);
        audio.bank.settings.relative = 0.25;
        let listener = Listener {
            ground: [0.0; 3],
            camera: [0.0, -100.0, 100.0],
            local: Some(1),
            view: None,
        };
        audio.add(&mut Event::new("UI"), world);
        audio.update(world, &listener);
        for relative in [-0.25, 0.25] {
            audio.bank.settings.relative = relative;
            audio.set_preferences([0.4, 0.2, 0.1]);
            audio.update(world, &listener);
            let expected = if relative < 0.0 {
                [0.3, 0.4, 0.2, 0.1]
            } else {
                [0.4, 0.3, 0.2, 0.1]
            };
            for (actual, expected) in audio.volumes.into_iter().zip(expected) {
                assert!((actual - expected).abs() < 1e-6);
            }
            let mut out = [0.0; 2];
            audio.mixer.render(&mut out);
            assert!((out[0] - expected[0] * 0.5).abs() < 1e-6);
            // Speech and music use separate stream gains.
            for (kind, expected) in [(Kind::Streaming, 0.2), (Kind::Music, 0.1)] {
                let mut p = audio.sounds.remove(0);
                p.channel = Channel::Stream;
                Arc::make_mut(p.event.info.as_mut().unwrap()).kind = kind;
                assert_eq!(audio.gains(&mut p, Some(world)), [expected; 2]);
                p.channel = Channel::Sample;
                audio.sounds.push(p);
            }
        }
        audio.set_preferences([0.0; 3]);
        audio.update(world, &listener);
        let mut out = [1.0; 2];
        audio.mixer.render(&mut out);
        assert_eq!(out, [0.0; 2]);
    }

    /// Source-derived pauseAudio/resumeAudio; synthetic tones: pausing the game
    /// holds a playing sound silent until it resumes, and a popup's pause without
    /// music leaves the music stream playing.
    #[test]
    fn pausing_holds_sounds_and_optionally_the_music() {
        let vfs = VirtualFileSystem::empty();
        let player = crate::playback::tests::playback();
        let world = player.world.core();
        let mut audio = audio(&vfs, vec![info("UI", ST_UI, AC_LOOP, 2, 0)]);
        let listener = Listener {
            ground: [0.0; 3],
            camera: [0.0, -100.0, 100.0],
            local: Some(1),
            view: None,
        };
        audio.add(&mut Event::new("UI"), world);
        audio.update(world, &listener);
        let mut out = [0.0; 2];
        let mut hear = |audio: &Audio| {
            out = [0.0; 2];
            audio.mixer.render(&mut out);
            out[0] != 0.0
        };
        assert!(hear(&audio));
        audio.pause(true, true);
        assert!(!hear(&audio));
        audio.pause(false, true);
        assert!(hear(&audio));
        // The same voice as the music stream.
        let mut p = audio.sounds.remove(0);
        Arc::make_mut(p.event.info.as_mut().unwrap()).kind = Kind::Music;
        audio.streams.push(p);
        audio.pause(true, false);
        assert!(hear(&audio));
        audio.pause(false, false);
        audio.pause(true, true);
        assert!(!hear(&audio));
    }

    /// Source-derived initFilters3D admission: only off-screen positional samples
    /// are muffled, once when they start; moving the view keeps that filter.
    #[test]
    fn low_pass_applies_at_off_screen_sample_start() {
        let vfs = VirtualFileSystem::empty();
        let player = crate::playback::tests::playback();
        let world = player.world.core();
        for (types, position, filtered) in [
            (ST_WORLD, [200.0, 100.0, 0.0], true),
            (ST_WORLD, [0.0, 100.0, 0.0], false),
            (ST_UI, [200.0, 100.0, 0.0], false),
        ] {
            let mut info = info("Muffled", types, AC_LOOP, 2, 0);
            Arc::make_mut(&mut info).low_pass_cutoff = 0.1;
            let mut audio = audio(&vfs, vec![info]);
            let mut listener = Listener {
                ground: [0.0; 3],
                camera: [0.0, -100.0, 100.0],
                local: Some(1),
                view: Some([
                    [0.0; 4],
                    [1.0, 0.0, 0.0, 0.0],
                    [0.0, 1.0, 0.0, 0.0],
                    [0.0, 0.0, 1.0, 0.0],
                    [1.0, 1.0, 0.01, 0.0],
                ]),
            };
            audio.update(world, &listener);
            audio.add(&mut Event::at("Muffled", position), world);
            audio.update(world, &listener);
            let mut p = match filtered || types == ST_WORLD {
                true => audio.sounds_3d.remove(0),
                false => audio.sounds.remove(0),
            };
            let gain = audio.gains(&mut p, Some(world))[1];
            let mut out = [0.0; 2];
            audio.mixer.render(&mut out);
            let alpha = if filtered {
                1.0 - (-std::f32::consts::PI * 0.1).exp()
            } else {
                1.0
            };
            assert!((out[1] / (0.5 * gain) - alpha).abs() < 1e-5);
            listener.view = None;
            audio.listen(&listener);
            audio.mixer.render(&mut out);
            assert!((out[1] / (0.5 * gain) - alpha * (2.0 - alpha)).abs() < 1e-5);
        }
    }

    /// Synthetic, source-derived: SoundManager::canPlayNow and MilesAudioManager's
    /// lists. An INTERRUPT event at its Limit replaces its oldest instance; a full 2-D
    /// sample set gives way to a higher priority; the 3-D volume falls off as
    /// MinRange / distance; a LOOP sound repeats until stopped, then finishes its clip.
    #[test]
    fn sounds_follow_limits_priorities_rolloff_and_loops() {
        let vfs = VirtualFileSystem::empty();
        let player = crate::playback::tests::playback();
        let world = player.world.core();
        let mut audio = audio(
            &vfs,
            vec![
                info("Gun", ST_UI, AC_INTERRUPT, 2, 2),
                info("Low", ST_UI, 0, 1, 0),
                info("High", ST_UI, 0, 3, 0),
                info("Shot", ST_WORLD, 0, 2, 0),
                info("Loop", ST_UI, AC_LOOP, 2, 0),
            ],
        );
        let listener = Listener {
            ground: [950.0, 1350.0, 0.0],
            camera: [950.0, 1350.0, 1000.0],
            local: Some(1),
            view: None,
        };
        audio.update(world, &listener);
        let handles: Vec<u32> = (0..3)
            .map(|_| {
                let h = audio.add(&mut Event::new("Gun"), world);
                audio.update(world, &listener);
                h
            })
            .collect();
        assert_eq!(audio.playing_2d(), ["Gun", "Gun"]);
        assert!(!audio.is_playing(handles[0]) && audio.is_playing(handles[2]));
        audio.reset();

        for _ in 0..4 {
            audio.add(&mut Event::new("Low"), world);
        }
        audio.update(world, &listener);
        audio.add(&mut Event::new("High"), world);
        audio.update(world, &listener);
        assert_eq!(audio.playing_2d(), ["Low", "Low", "Low", "High"]);
        audio.reset();

        // The microphone is a third of the way up (MicrophoneMaxPercentage), so a sound
        // on the ground 400 away to the right is about 417 from it.
        audio.add(&mut Event::at("Shot", [1350.0, 1350.0, 0.0]), world);
        audio.update(world, &listener);
        let mut p = audio.sounds_3d.remove(0);
        let [left, right] = audio.gains(&mut p, Some(world));
        let d = distance(audio.microphone, [1350.0, 1350.0, 0.0]);
        // ZoomMaxDistance is exceeded: 3-D sounds play at 80 % of the 3-D volume.
        let expected = 0.8 * 0.8 * 100.0 / d;
        assert!((right - expected).abs() < 1e-4, "{right} {expected}");
        assert!(left < right, "the sound is on the listener's right");
        audio.reset();

        let handle = audio.add(&mut Event::new("Loop"), world);
        audio.update(world, &listener);
        // Each audio frame is shorter than a clip, as with real sounds.
        for _ in 0..4 {
            render(&audio, 80);
            audio.update(world, &listener);
            assert!(audio.is_playing(handle));
        }
        audio.remove(handle);
        audio.update(world, &listener);
        render(&audio, 250);
        audio.update(world, &listener);
        assert!(!audio.is_playing(handle));
    }
}
