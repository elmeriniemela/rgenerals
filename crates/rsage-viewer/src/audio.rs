//! Basic sound (presentation only, see docs/VIEWER.md#audio): stock AudioEvents for
//! weapon shots, unit voices, deaths and new units. Nothing here feeds back into the
//! world. Not ported: 3D panning, priorities, music, speech and ambient/loop sounds.
use rsage_assets::data::{Catalog, Entry, Things, Value};
use rsage_assets::vfs::VirtualFileSystem;
use std::collections::HashMap;
use std::sync::Arc;

/// `GetRegistryLanguage` of the stock English install.
const LANGUAGE: &str = "english";

/// One `AudioEventInfo`, seeded from DefaultSoundEffect (parseAudioEventDefinition).
#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    pub sounds: Vec<String>,
    pub volume: f32,
    pub volume_shift: f32,
    /// `m_pitchShiftMin/Max` (1 + PitchShift / 100).
    pub pitch: [f32; 2],
    pub limit: usize,
    pub min_range: f32,
    pub max_range: f32,
    /// theAudioControlNames and theSoundTypeNames bits, upper case.
    pub control: Vec<String>,
    pub kind: Vec<String>,
}
impl Event {
    fn has(bits: &[String], name: &str) -> bool {
        bits.iter().any(|b| b.eq_ignore_ascii_case(name))
    }
    /// `AudioManager::shouldPlayLocally` for an owner; every other player counts as an
    /// enemy (relationships are not exposed to the viewer).
    pub fn plays_for(&self, owner: Option<u32>, local: Option<u32>) -> bool {
        let kind = &self.kind;
        if Self::has(kind, "EVERYONE")
            || !["PLAYER", "ALLIES", "ENEMIES"]
                .iter()
                .any(|k| Self::has(kind, k))
        {
            return true;
        }
        let Some(owner) = owner else {
            return Self::has(kind, "PLAYER") && Self::has(kind, "UI");
        };
        if Self::has(kind, "PLAYER") {
            return Some(owner) == local;
        }
        Self::has(kind, "ENEMIES") && Some(owner) != local
    }
}

/// The sound event names of one thing template ("NoSound" is none).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Unit {
    pub select: Option<String>,
    pub move_to: Option<String>,
    pub attack: Option<String>,
    pub guard: Option<String>,
    /// UnitSpecificSounds VoiceCreate.
    pub create: Option<String>,
    /// The Sound nuggets of its death FX lists.
    pub die: Vec<String>,
    /// FireSound per weapon set and slot.
    pub fire: Vec<[Option<String>; 3]>,
}

/// Every AudioEvent and the sounds of the world's templates.
pub struct Bank {
    pub events: HashMap<String, Event>,
    /// Per sim template index.
    pub units: Vec<Unit>,
    /// AudioSettings AudioRoot\SoundsFolder and SoundsExtension.
    folder: String,
    extension: String,
}

fn text(value: &Value) -> Option<&str> {
    match value {
        Value::Str(s) => Some(s),
        Value::Tokens(t) | Value::Strings(t) => t.first().map(String::as_str),
        _ => None,
    }
}
fn tokens(value: &Value) -> Vec<String> {
    match value {
        Value::Str(s) => vec![s.clone()],
        Value::Tokens(t) | Value::Strings(t) | Value::Flags(t) => t.clone(),
        _ => vec![],
    }
}
fn sound(value: Option<&Value>) -> Option<String> {
    value
        .and_then(text)
        .filter(|s| !s.eq_ignore_ascii_case("NoSound"))
        .map(str::to_owned)
}
fn last<'a>(fields: &'a [Entry], token: &str) -> Option<&'a Value> {
    fields
        .iter()
        .rev()
        .find(|e| e.token == token)
        .map(|e| &e.value)
}

impl Event {
    /// `initFromINI` over a copy of `base`.
    fn apply(mut self, fields: &[Entry]) -> Self {
        for e in fields {
            let real = match &e.value {
                Value::Real(r) => Some(*r),
                Value::Int(i) => Some(*i as f32),
                _ => None,
            };
            match e.token.as_str() {
                "Sounds" => self.sounds = tokens(&e.value),
                "Volume" => self.volume = real.unwrap_or(self.volume),
                "VolumeShift" => self.volume_shift = real.unwrap_or(self.volume_shift),
                "Limit" => self.limit = real.map_or(self.limit, |l| l.max(0.0) as usize),
                "MinRange" => self.min_range = real.unwrap_or(self.min_range),
                "MaxRange" => self.max_range = real.unwrap_or(self.max_range),
                "Control" => self.control = tokens(&e.value),
                "Type" => self.kind = tokens(&e.value),
                "PitchShift" => {
                    let t = tokens(&e.value);
                    let shift = |i: usize| t.get(i).and_then(|v| v.parse::<f32>().ok());
                    if let (Some(min), Some(max)) = (shift(0), shift(1)) {
                        self.pitch = [1.0 + min / 100.0, 1.0 + max / 100.0];
                    }
                }
                _ => {}
            }
        }
        self
    }
}

impl Bank {
    pub fn load(
        catalog: &Catalog,
        templates: &[rsage_sim::objects::ThingTemplate],
    ) -> Result<Self, String> {
        let things = Things::build(catalog).map_err(|e| e.to_string())?;
        let empty = Event {
            sounds: vec![],
            volume: 1.0,
            volume_shift: 0.0,
            pitch: [1.0, 1.0],
            limit: 0,
            min_range: 0.0,
            max_range: 0.0,
            control: vec![],
            kind: vec![],
        };
        let base = catalog
            .definitions("AudioEvent", "DefaultSoundEffect")
            .iter()
            .fold(empty, |e, b| e.apply(&b.fields));
        let mut events = HashMap::new();
        for block in catalog.of_kind("AudioEvent") {
            let start = events.remove(block.name()).unwrap_or_else(|| base.clone());
            events.insert(block.name().to_owned(), Event::apply(start, &block.fields));
        }
        let fx_sounds = |name: &str| -> Vec<String> {
            let blocks = catalog.definitions("FXList", name);
            let Some(block) = blocks.last() else {
                return vec![];
            };
            block
                .fields
                .iter()
                .filter(|e| e.token == "Sound")
                .filter_map(|e| match &e.value {
                    Value::Block { fields, .. } => sound(last(fields, "Name")),
                    _ => None,
                })
                .collect()
        };
        let weapon_sound = |weapon: &str| {
            let blocks = catalog.definitions("Weapon", weapon);
            sound(blocks.last().and_then(|b| last(&b.fields, "FireSound")))
        };
        let units = templates
            .iter()
            .map(|t| {
                let Some(thing) = things.get(&t.name) else {
                    return Unit::default();
                };
                let specific = |token: &str| match thing.field("UnitSpecificSounds") {
                    Some(Value::Block { fields, .. }) => sound(last(fields, token)),
                    _ => None,
                };
                // Each weapon set's slots' FireSound.
                let fire = t
                    .weapon_sets
                    .iter()
                    .map(|s| {
                        [0, 1, 2].map(|slot| {
                            s.definitions
                                .as_ref()
                                .and_then(|d| d.slot(slot))
                                .and_then(|w| weapon_sound(&w.weapon))
                        })
                    })
                    .collect();
                Unit {
                    select: sound(thing.field("VoiceSelect")),
                    move_to: sound(thing.field("VoiceMove")),
                    attack: sound(thing.field("VoiceAttack")),
                    guard: sound(thing.field("VoiceGuard")),
                    create: specific("VoiceCreate"),
                    die: death_fx(thing)
                        .iter()
                        .flat_map(|fx| fx_sounds(fx))
                        .collect(),
                    fire,
                }
            })
            .collect();
        let settings = catalog.of_kind("AudioSettings").last();
        let setting = |token: &str, default: &str| {
            settings
                .and_then(|b| last(&b.fields, token))
                .and_then(text)
                .unwrap_or(default)
                .to_owned()
        };
        Ok(Bank {
            events,
            units,
            folder: format!(
                "{}/{}",
                setting("AudioRoot", "Data\\Audio"),
                setting("SoundsFolder", "Sounds")
            )
            .replace('\\', "/"),
            extension: setting("SoundsExtension", "wav"),
        })
    }
    /// `generateFilename` for one sound: the localized path first (adjustForLocalization).
    pub fn paths(&self, sound: &str) -> [String; 2] {
        let (folder, extension) = (&self.folder, &self.extension);
        [
            format!("{folder}/{LANGUAGE}/{sound}.{extension}"),
            format!("{folder}/{sound}.{extension}"),
        ]
    }
}

/// The INITIAL FX lists of the first SlowDeathBehavior, else an FXListDie that applies
/// to every death type (the death type is not visible to the viewer).
fn death_fx(thing: &rsage_assets::data::ThingTemplate) -> Vec<String> {
    let module = |name: &str| {
        thing
            .behaviors
            .iter()
            .find(|m| m.module.name == name)
            .map(|m| &m.module.fields)
    };
    if let Some(fields) = module("SlowDeathBehavior") {
        return fields
            .iter()
            .filter(|e| e.token == "FX")
            .map(|e| tokens(&e.value))
            .filter(|t| t.len() == 2 && t[0].eq_ignore_ascii_case("INITIAL"))
            .map(|t| t[1].clone())
            .collect();
    }
    match module("FXListDie") {
        Some(fields) if last(fields, "DeathTypes").is_none() => last(fields, "DeathFX")
            .and_then(text)
            .map(str::to_owned)
            .into_iter()
            .collect(),
        _ => vec![],
    }
}

/// One object as the viewer saw it at the end of a tick.
#[derive(Debug, Clone, PartialEq)]
pub struct Seen {
    pub id: u32,
    pub template: usize,
    pub player: u32,
    pub position: [f32; 3],
    pub shots: u32,
    pub slot: usize,
    /// The object's current weapon set.
    pub set: usize,
    pub alive: bool,
}
/// What a tick did that has a sound.
#[derive(Debug, Clone, PartialEq)]
pub enum Cue {
    Fire(Seen),
    Die(Seen),
    Create(Seen),
}

pub fn seen(world: &rsage_scenario::World) -> Vec<Seen> {
    world
        .core()
        .objects()
        .map(|o| Seen {
            id: o.actor.id,
            template: o.template,
            player: o.actor.player,
            position: o.position,
            shots: o.actor.shots,
            slot: o.current_slot(),
            set: o.weapon_set.unwrap_or(0),
            alive: o.actor.health > 0.0,
        })
        .collect()
}
/// The cues between two consecutive views of the world.
pub fn cues(before: &[Seen], after: &[Seen]) -> Vec<Cue> {
    let old: HashMap<u32, &Seen> = before.iter().map(|s| (s.id, s)).collect();
    let mut out = vec![];
    for s in after {
        match old.get(&s.id) {
            None => out.push(Cue::Create(s.clone())),
            Some(o) => {
                if s.shots > o.shots {
                    out.push(Cue::Fire(s.clone()));
                }
                if o.alive && !s.alive {
                    out.push(Cue::Die(s.clone()));
                }
            }
        }
    }
    let new: HashMap<u32, ()> = after.iter().map(|s| (s.id, ())).collect();
    out.extend(
        before
            .iter()
            .filter(|s| s.alive && !new.contains_key(&s.id))
            .map(|s| Cue::Die(s.clone())),
    );
    out
}

/// A decided playback: the file, its volume and speed (pitch).
#[derive(Debug, Clone, PartialEq)]
pub struct Play {
    pub event: String,
    pub paths: [String; 2],
    pub volume: f32,
    pub speed: f32,
    /// Stop the oldest instance first (INTERRUPT at the Limit).
    pub interrupt: bool,
}

/// Where the listener is and who it is (the local player).
pub struct Listener<'w> {
    pub position: [f32; 3],
    pub local: Option<u32>,
    pub world: &'w rsage_scenario::World,
}

/// The audio output (absent without a device) and the decision state.
pub struct Audio<'a> {
    pub bank: Bank,
    vfs: &'a VirtualFileSystem,
    sink: Option<rodio::MixerDeviceSink>,
    playing: Vec<(String, rodio::Player)>,
    cache: HashMap<String, Arc<[u8]>>,
    random: u64,
}

impl<'a> Audio<'a> {
    pub fn new(vfs: &'a VirtualFileSystem, bank: Bank, output: bool) -> Self {
        let sink = output
            .then(|| match rodio::DeviceSinkBuilder::open_default_sink() {
                Ok(mut sink) => {
                    sink.log_on_drop(false);
                    Some(sink)
                }
                Err(error) => {
                    eprintln!("audio disabled: {error}");
                    None
                }
            })
            .flatten();
        Audio {
            bank,
            vfs,
            sink,
            playing: vec![],
            cache: HashMap::new(),
            random: 0x9E37_79B9_7F4A_7C15,
        }
    }
    /// GameAudioRandomValueReal stand-in (presentation only, never the logic streams).
    fn random(&mut self, low: f32, high: f32) -> f32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 7;
        self.random ^= self.random << 17;
        low + (high - low) * ((self.random >> 40) as f32 / (1u64 << 24) as f32)
    }
    /// Decide whether and how `event` plays for an owner at an optional position.
    pub fn decide(
        &mut self,
        event: &str,
        owner: Option<u32>,
        position: Option<[f32; 3]>,
        listener: &Listener,
    ) -> Option<Play> {
        let e = self.bank.events.get(event)?.clone();
        if e.sounds.is_empty() || !e.plays_for(owner, listener.local) {
            return None;
        }
        let world = Event::has(&e.kind, "WORLD");
        let mut volume = e.volume * self.random(1.0 + e.volume_shift, 1.0);
        match position.filter(|_| world) {
            Some(p) => {
                // GameSounds: SHROUDED sounds need a clear cell for the local player.
                if Event::has(&e.kind, "SHROUDED")
                    && let Some(local) = listener.local
                    && listener
                        .world
                        .core()
                        .shroud_status(local, [p[0], p[1]])
                        .is_some_and(|s| s != rsage_sim::shroud::Status::Clear)
                {
                    return None;
                }
                // Linear falloff from MinRange to MaxRange (Miles' rolloff is not ported).
                let d = (0..3)
                    .map(|i| (p[i] - listener.position[i]).powi(2))
                    .sum::<f32>()
                    .sqrt();
                if d >= e.max_range {
                    return None;
                }
                if d > e.min_range {
                    volume *= (e.max_range - d) / (e.max_range - e.min_range);
                }
                // Default3DSoundVolume.
                volume *= 0.8;
            }
            // DefaultSoundVolume with Relative2DVolume -10%.
            None => volume *= 0.8 * 0.9,
        }
        // AudioSettings MinSampleVolume.
        if volume < 0.02 {
            return None;
        }
        self.playing.retain(|(_, p)| !p.empty());
        let interrupt = Event::has(&e.control, "INTERRUPT");
        let count = self.playing.iter().filter(|(n, _)| n == event).count();
        if e.limit > 0 && count >= e.limit && !interrupt {
            return None;
        }
        // A fresh AudioEventRTS copy: RANDOM picks any sound, otherwise the first.
        let which = if Event::has(&e.control, "RANDOM") {
            (self.random(0.0, e.sounds.len() as f32) as usize).min(e.sounds.len() - 1)
        } else {
            0
        };
        Some(Play {
            event: event.to_owned(),
            paths: self.bank.paths(&e.sounds[which]),
            volume,
            speed: self.random(e.pitch[0], e.pitch[1]),
            interrupt: e.limit > 0 && count >= e.limit,
        })
    }
    /// The bytes of the first existing path.
    pub fn bytes(&mut self, paths: &[String; 2]) -> Option<Arc<[u8]>> {
        for path in paths {
            if let Some(bytes) = self.cache.get(path) {
                return Some(bytes.clone());
            }
            if let Ok(bytes) = self.vfs.read(path) {
                let bytes: Arc<[u8]> = bytes.into();
                self.cache.insert(path.clone(), bytes.clone());
                return Some(bytes);
            }
        }
        None
    }
    pub fn play(
        &mut self,
        event: &str,
        owner: Option<u32>,
        position: Option<[f32; 3]>,
        listener: &Listener,
    ) {
        if self.sink.is_none() {
            return;
        }
        let Some(play) = self.decide(event, owner, position, listener) else {
            return;
        };
        let Some(bytes) = self.bytes(&play.paths) else {
            return;
        };
        let Ok(source) = rodio::Decoder::new(std::io::Cursor::new(bytes)) else {
            return;
        };
        if play.interrupt
            && let Some(i) = self.playing.iter().position(|(n, _)| *n == play.event)
        {
            self.playing.remove(i).1.stop();
        }
        let player = rodio::Player::connect_new(self.sink.as_ref().unwrap().mixer());
        player.set_volume(play.volume);
        player.set_speed(play.speed);
        player.append(source);
        self.playing.push((play.event, player));
    }
    /// Play the tick cues: shots, deaths and the local player's new units.
    pub fn hear(&mut self, cues: Vec<Cue>, listener: &Listener) {
        for cue in cues {
            let (seen, names) = match &cue {
                Cue::Fire(s) => (
                    s,
                    self.unit(s.template)
                        .fire
                        .get(s.set)
                        .and_then(|f| f[s.slot.min(2)].clone())
                        .into_iter()
                        .collect(),
                ),
                Cue::Die(s) => (s, self.unit(s.template).die.clone()),
                Cue::Create(s) => (s, self.unit(s.template).create.iter().cloned().collect()),
            };
            let names: Vec<String> = names;
            for name in names {
                self.play(&name, Some(seen.player), Some(seen.position), listener);
            }
        }
    }
    /// The unit's voice for a command it was given (no position: UI voices).
    pub fn voice(
        &mut self,
        template: usize,
        pick: fn(&Unit) -> &Option<String>,
        owner: u32,
        listener: &Listener,
    ) {
        if let Some(name) = pick(self.unit(template)).clone() {
            self.play(&name, Some(owner), None, listener);
        }
    }
    fn unit(&self, template: usize) -> &Unit {
        static NONE: std::sync::OnceLock<Unit> = std::sync::OnceLock::new();
        self.bank
            .units
            .get(template)
            .unwrap_or_else(|| NONE.get_or_init(Unit::default))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(id: u32, shots: u32, alive: bool) -> Seen {
        Seen {
            id,
            template: 0,
            player: 1,
            position: [0.0; 3],
            shots,
            slot: 0,
            set: 0,
            alive,
        }
    }

    /// Synthetic: a shot, a death in place, a removal and a new object.
    #[test]
    fn cues_follow_shots_deaths_and_new_objects() {
        let before = [seen(1, 3, true), seen(2, 0, true), seen(3, 0, true)];
        let after = [seen(1, 4, true), seen(2, 0, false), seen(4, 0, true)];
        assert_eq!(
            cues(&before, &after),
            vec![
                Cue::Fire(after[0].clone()),
                Cue::Die(after[1].clone()),
                Cue::Create(after[2].clone()),
                Cue::Die(before[2].clone()),
            ]
        );
    }

    #[test]
    fn owner_filters_follow_should_play_locally() {
        let event = |kind: &[&str]| Event {
            sounds: vec![],
            volume: 1.0,
            volume_shift: 0.0,
            pitch: [1.0; 2],
            limit: 0,
            min_range: 0.0,
            max_range: 0.0,
            control: vec![],
            kind: kind.iter().map(|k| k.to_string()).collect(),
        };
        let voice = event(&["ui", "voice", "player"]);
        assert!(voice.plays_for(Some(1), Some(1)));
        assert!(!voice.plays_for(Some(2), Some(1)));
        assert!(event(&["world", "shrouded", "everyone"]).plays_for(Some(2), Some(1)));
        assert!(event(&["world", "enemies"]).plays_for(Some(2), Some(1)));
        assert!(!event(&["world", "allies"]).plays_for(Some(2), Some(1)));
    }

    /// Stock data: the Crusader's voices, gun and death resolve to stock WAV files that
    /// decode without an output device.
    #[test]
    fn stock_crusader_sounds_resolve_and_decode() {
        let Some(profile) = rsage_assets::profile::local() else {
            return;
        };
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut session = rsage_scenario::Session::default();
        let vfs = session.mount(&profile).unwrap();
        let path = root.join("scenarios/skirmish-play-usa.json");
        let prepared = rsage_scenario::load_with_vfs(vfs, &path).unwrap();
        let catalog = Catalog::load(vfs).unwrap();
        let bank = Bank::load(&catalog, &prepared.templates).unwrap();
        let crusader = prepared
            .templates
            .iter()
            .position(|t| t.name == "AmericaTankCrusader")
            .unwrap();
        let unit = bank.units[crusader].clone();
        assert_eq!(unit.select.as_deref(), Some("CrusaderTankVoiceSelect"));
        assert_eq!(unit.fire[0][0].as_deref(), Some("CrusaderTankWeapon"));
        assert_eq!(unit.create.as_deref(), Some("CrusaderTankVoiceCreate"));
        assert!(unit.die.iter().any(|d| d == "Explosion"), "{:?}", unit.die);
        let gun = &bank.events["CrusaderTankWeapon"];
        assert_eq!(gun.sounds, ["vcruweaa", "vcruweab", "vcruweac"]);
        assert_eq!((gun.limit, gun.volume), (2, 0.9));
        // DefaultSoundEffect's ranges carry over.
        assert_eq!((gun.min_range, gun.max_range), (175.0, 800.0));
        let world = &prepared.initial;
        let listener = Listener {
            position: [0.0; 3],
            local: Some(1),
            world,
        };
        let mut audio = Audio::new(vfs, bank, false);
        for (event, owner) in [("CrusaderTankVoiceSelect", 1), ("CrusaderTankWeapon", 2)] {
            let play = audio.decide(event, Some(owner), None, &listener).unwrap();
            let bytes = audio
                .bytes(&play.paths)
                .unwrap_or_else(|| panic!("{play:?}"));
            rodio::Decoder::new(std::io::Cursor::new(bytes)).unwrap();
        }
        assert!(
            audio
                .decide("CrusaderTankVoiceSelect", Some(2), None, &listener)
                .is_none(),
            "an enemy's selection voice is not heard"
        );
    }
}
