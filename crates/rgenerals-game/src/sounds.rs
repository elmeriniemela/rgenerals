//! Where sounds start (presentation only, docs/GAME.md#audio): the original
//! `addAudioEvent` and `Eva::setShouldPlay` call sites, observed through each logic
//! frame's outputs (shots, notices, FX), the state the client reads each frame (power,
//! money, rank, veterancy, disabled state, superweapon timers) and the local player's
//! interface actions, played through `audio::Audio` and `eva::Eva`.
use crate::audio::{Audio, Event, Owner, last, sound};
use crate::eva::Eva;
use crate::particles::FxSound;
use rgenerals_assets::data::{Catalog, Things, Value};
use rgenerals_sim::objects::body::BodyDamage;
use rgenerals_sim::objects::{Notice, SoundSource, World};
use rgenerals_sim::players::Relationship;
use std::collections::{HashMap, HashSet};

/// A weapon's FireSound and FireSoundLoopTime (frames).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Fire {
    pub sound: Option<String>,
    pub loop_frames: u32,
}

/// One logic frame's weapon shot, with the shooter's weapon set at the time.
#[derive(Debug, Clone, PartialEq)]
pub struct Shot {
    pub source: u32,
    pub template: usize,
    pub set: usize,
    pub slot: usize,
    pub tick: u32,
}
/// The sound-relevant outputs of the logic frames since the host last took them.
#[derive(Debug, Clone, Default)]
pub struct Pending {
    pub shots: Vec<Shot>,
    pub notices: Vec<Notice>,
    pub fx: Vec<FxSound>,
    /// W3DTruckDraw's sounds, by object.
    pub trucks: Vec<(u32, TruckSound)>,
    /// BeaconClientUpdate's radar pulses: position and frames to live.
    pub beacon_pulses: Vec<([f32; 3], u32)>,
}
/// `W3DTruckDraw::doDrawModule`'s landing sound and its powerslide sound starting
/// (true) or stopping (false).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TruckSound {
    Landing,
    Powerslide(bool),
}
impl Pending {
    /// Record one finished logic frame.
    pub fn frame(&mut self, core: &rgenerals_sim::objects::World) {
        for s in core.shots() {
            if let Some(o) = core.object(s.source) {
                self.shots.push(Shot {
                    source: s.source,
                    template: o.template,
                    set: o.weapon_set.unwrap_or(0),
                    slot: s.slot,
                    tick: core.tick(),
                });
            }
        }
        self.notices.extend_from_slice(core.notices());
    }
}

/// What `pickAndPlayUnitVoiceResponse` plays: a template voice, or a special power
/// module's InitiateSound (`None`: the module has none).
#[derive(Debug, Clone, PartialEq)]
pub enum Response {
    Voice(Voice),
    Initiate(Option<String>),
}

/// Which of a ThingTemplate's sounds a command answers with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Voice {
    /// A ThingTemplate field (VoiceSelect, VoiceMove, ...).
    Field(&'static str),
    /// A UnitSpecificSounds entry.
    PerUnit(&'static str),
}

/// The sounds of every template and the persistent events that remember their last
/// sound (`setPlayingAudioIndex` on the template's AudioEventRTS).
pub struct Triggers {
    /// Per template index: its Voice*/Sound* fields and UnitSpecificSounds.
    fields: Vec<HashMap<String, String>>,
    /// Per template index: the Voice*/Sound* fields set to NoSound (an event that
    /// plays nothing, so no fallback applies).
    silent: Vec<HashSet<String>>,
    per_unit: Vec<HashMap<String, String>>,
    /// Per template index: each special power module's SpecialPowerTemplate and
    /// InitiateSound, in module order.
    initiates: Vec<Vec<(String, Option<String>)>>,
    /// Per template index: its contain module's EnterSound and ExitSound.
    contain: Vec<(Option<String>, Option<String>)>,
    modules: Vec<HashMap<(String, String), String>>,
    module_loops: HashMap<(u32, SoundSource), u32>,
    /// Per template index, weapon set and slot.
    fire: Vec<Vec<[Fire; 3]>>,
    /// Per template index: whether its RadarPriority puts it on the radar (radar data).
    on_radar: Vec<bool>,
    /// Each template's StealthUpdate EVA events: (enemy detection, own detection).
    stealth_eva: Vec<(Option<String>, Option<String>)>,
    events: HashMap<(usize, Voice), Event>,
    /// FiringTracker: per object, the looping fire sound's handle and stop frame.
    looping: HashMap<u32, (u32, u32)>,
    /// MiscAudio by field.
    misc: HashMap<String, String>,
    /// Per upgrade: whether it has a DisplayName, ResearchSound and UnitSpecificSound.
    upgrades: HashMap<String, (bool, Option<String>, Option<String>)>,
    /// Per SpecialPower template.
    powers: HashMap<String, Power>,
    /// Per CommandButton: its UnitSpecificSound.
    buttons: HashMap<String, String>,
    /// The static events of the call sites that keep one (`static AudioEventRTS`).
    statics: HashMap<&'static str, Event>,
    pub eva: Eva,
    pub radar: Radar,
    /// The script radar events already created.
    script_radar: usize,
    /// A loaded save: the next frame takes the world's state as already seen (the
    /// original restores InGameUI's `m_evaReadyPlayed` and the radar's events, and no
    /// promotion or disable edge happens on load).
    pub loaded: bool,
    /// `InGameUI::message` labels from the radar's call sites, for the host.
    pub messages: Vec<String>,
    seen: Seen,
    /// Per object: its drawable, move state and turret sounds.
    units: HashMap<u32, Unit>,
    /// Per container: OpenContain's m_lastLoadSoundFrame and m_lastUnloadSoundFrame.
    loads: HashMap<u32, (Option<u32>, Option<u32>)>,
    /// Per truck: its TruckPowerslideSound's playing handle.
    slides: HashMap<u32, u32>,
    /// Map objects' `objectSoundAmbient*` customization by object id.
    pub map_ambient: std::collections::BTreeMap<u32, rgenerals_scenario::map_objects::MapAmbient>,
}

/// `AudioEventInfo::isPermanentSound`: looping forever.
fn permanent(info: &crate::audio::Info) -> bool {
    info.control & crate::audio::AC_LOOP != 0 && info.loop_count == 0
}
/// `m_customSoundAmbientInfo`: none, the no-sound marker, or a customized info.
#[derive(Debug, Clone, Default)]
enum Custom {
    #[default]
    None,
    Off,
    Info(std::sync::Arc<crate::audio::Info>),
}
/// An object's ongoing sounds.
#[derive(Default)]
struct Unit {
    /// Drawable::m_ambientSound (its event name) and its playing handle.
    ambient: Option<String>,
    custom: Custom,
    /// `m_ambientSoundEnabledFromScript`.
    script_enabled: bool,
    handle: Option<u32>,
    /// The body damage state the client last saw.
    state: Option<BodyDamage>,
    /// `m_ambientSoundEnabled`.
    enabled: bool,
    /// AIInternalMoveToState's started move sounds and `m_ambientPlayingHandle`.
    move_sounds: u32,
    move_loop: Option<u32>,
    /// TurretAI::m_turretRotOrPitchSound's handle.
    turret: Option<u32>,
    /// MissileLauncherBuildingUpdate's `m_openIdleAudio` handle.
    door: Option<u32>,
    /// JetTakeoffOrLandingState::m_landingSoundPlayed.
    screeched: bool,
}

/// A SpecialPower template's type (`Enum`), initiate sounds and PublicTimer.
#[derive(Debug, Clone, Default)]
struct Power {
    kind: String,
    initiate: Option<String>,
    at_location: Option<String>,
    public_timer: bool,
}
impl Power {
    /// The EVA superweapon family of the original's type tests.
    fn superweapon(&self) -> Option<&'static str> {
        match self.kind.as_str() {
            "SPECIAL_PARTICLE_UPLINK_CANNON"
            | "SUPW_SPECIAL_PARTICLE_UPLINK_CANNON"
            | "LAZR_SPECIAL_PARTICLE_UPLINK_CANNON" => Some("PARTICLECANNON"),
            "SPECIAL_NEUTRON_MISSILE"
            | "NUKE_SPECIAL_NEUTRON_MISSILE"
            | "SUPW_SPECIAL_NEUTRON_MISSILE" => Some("NUKE"),
            "SPECIAL_SCUD_STORM" => Some("SCUDSTORM"),
            _ => None,
        }
    }
    /// SpecialPowerModule::aboutToDoSpecialPower's launched messages.
    fn launched(&self) -> Option<&'static str> {
        self.superweapon().or(match self.kind.as_str() {
            "SPECIAL_GPS_SCRAMBLER" | "SLTH_SPECIAL_GPS_SCRAMBLER" => Some("GPS_SCRAMBLER"),
            "SPECIAL_SNEAK_ATTACK" => Some("SNEAK_ATTACK"),
            _ => None,
        })
    }
}

/// `RadarEventType`.
const RADAR_CONSTRUCTION: u8 = 1;
const RADAR_UPGRADE: u8 = 2;
const RADAR_UNDER_ATTACK: u8 = 3;
const RADAR_INFORMATION: u8 = 4;
const RADAR_BEACON_PULSE: u8 = 5;
const RADAR_INFILTRATION: u8 = 6;
const RADAR_BATTLE_PLAN: u8 = 7;
const RADAR_STEALTH_DISCOVERED: u8 = 8;
const RADAR_STEALTH_NEUTRALIZED: u8 = 9;
const RADAR_FAKE: u8 = 10;
/// One `RadarEvent`.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RadarEvent {
    pub kind: u8,
    pub created: u32,
    /// `dieFrame` and `fadeFrame` (half a second before it).
    pub die: u32,
    pub fade: u32,
    pub at: [f32; 3],
    /// `active`: cleared by Radar::update after the die frame.
    pub active: bool,
    sound_played: bool,
    /// `createPlayerEvent`: the player whose color it takes.
    pub owner: Option<u32>,
}
impl RadarEvent {
    /// `radarColorLookupTable`'s two colors, or `createPlayerEvent`'s: the player's
    /// color and the same less three quarters of each channel.
    pub fn colors(&self, house: impl Fn(u32) -> [u8; 3]) -> [[u8; 4]; 2] {
        if let Some(owner) = self.owner {
            let [r, g, b] = house(owner);
            let dark = |v: u8| v - (f32::from(v) * 0.75) as u8;
            return [[r, g, b, 255], [dark(r), dark(g), dark(b), 255]];
        }
        match self.kind {
            RADAR_CONSTRUCTION => [[128, 128, 255, 255], [128, 255, 255, 255]],
            RADAR_UPGRADE => [[128, 0, 64, 255], [255, 185, 220, 255]],
            RADAR_UNDER_ATTACK => [[255, 0, 0, 255], [255, 128, 128, 255]],
            RADAR_INFORMATION | RADAR_BEACON_PULSE => [[255, 255, 0, 255], [255, 255, 128, 255]],
            RADAR_INFILTRATION => [[0, 255, 255, 255], [128, 255, 255, 255]],
            RADAR_BATTLE_PLAN => [[255; 4], [255; 4]],
            RADAR_STEALTH_DISCOVERED | RADAR_STEALTH_NEUTRALIZED => {
                [[0, 255, 0, 255], [0, 128, 0, 255]]
            }
            _ => [[0; 4]; 2],
        }
    }
    /// W3DRadar::drawEvents draws every active event but a fake one.
    pub fn drawn(&self) -> bool {
        self.active && self.kind != RADAR_FAKE
    }
    /// A beacon pulse (`drawSingleBeaconEvent`, without the RadarEvent sound).
    pub fn beacon(&self) -> bool {
        self.kind == RADAR_BEACON_PULSE
    }
}
/// `Radar::m_event`: the last MAX_RADAR_EVENTS events, and `m_lastRadarEvent`
/// (saved in CHUNK_Radar).
#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct Radar {
    pub events: Vec<RadarEvent>,
    next: usize,
    last: Option<usize>,
    /// ControlBar's radar attack glow: the frames left and whether WinUAttack is
    /// enabled (its normal image; disabled shows the highlighted one).
    #[serde(skip)]
    pub glow: Option<(u32, bool)>,
}
impl Radar {
    /// `ControlBar::triggerRadarAttackGlow`: RADAR_ATTACK_GLOW_FRAMES, starting disabled.
    fn trigger_glow(&mut self) {
        self.glow = Some((150, false));
    }
    /// `ControlBar::updateRadarAttackGlow`, once a client frame: the window flips every
    /// RADAR_ATTACK_GLOW_NUM_TIMES frames and is enabled again at the end.
    pub fn update_glow(&mut self) {
        if let Some((left, enabled)) = &mut self.glow {
            *left -= 1;
            if *left == 0 {
                self.glow = None;
            } else if *left % 15 == 0 {
                *enabled = !*enabled;
            }
        }
    }
    /// WinUAttack shows its disabled (highlighted) image.
    pub fn glowing(&self) -> bool {
        self.glow.is_some_and(|(_, enabled)| !enabled)
    }
    /// `createEvent` with its default four seconds to live.
    fn create(&mut self, kind: u8, frame: u32, at: [f32; 3]) {
        self.create_for(kind, frame, at, 30 * 4);
    }
    /// `createEvent` living `frames`.
    fn create_for(&mut self, kind: u8, frame: u32, at: [f32; 3], frames: u32) {
        let die = frame + frames;
        let event = RadarEvent {
            kind,
            created: frame,
            die,
            fade: die - 15,
            at,
            active: true,
            sound_played: false,
            owner: None,
        };
        if self.events.len() < 64 {
            self.events.push(event);
        } else {
            self.events[self.next] = event;
        }
        if kind != RADAR_BEACON_PULSE {
            self.last = Some(self.next);
        }
        self.next = (self.next + 1) % 64;
    }
    /// `getLastEventLoc` (Space looks there).
    pub fn last_event(&self) -> Option<[f32; 3]> {
        self.last.map(|i| self.events[i].at)
    }
    /// `Radar::update`: events past their die frame stop drawing.
    fn update(&mut self, frame: u32) {
        for e in &mut self.events {
            if e.active && e.created != 0 && frame > e.die {
                e.active = false;
            }
        }
    }
    /// `Radar::tryEvent`: no new event while one of the type is recent and close. The
    /// original's distance lacks parentheses (`a.x - p.x * a.x - p.x + ...`), so on
    /// stock coordinates any recent event of the type counts as close.
    fn try_event(&mut self, kind: u8, frame: u32, p: [f32; 3]) -> bool {
        for e in &self.events {
            if e.kind != kind {
                continue;
            }
            let a = e.at;
            let d = a[0] - p[0] * a[0] - p[0] + a[1] - p[1] * a[1] - p[1];
            if d <= 250.0 * 250.0 && frame.wrapping_sub(e.created) < 300 {
                return false;
            }
        }
        self.create(kind, frame, p);
        true
    }
}

/// What the client last read (the edges it reports on).
#[derive(Default)]
struct Seen {
    money: Option<u32>,
    radar: Option<bool>,
    rank: Option<i32>,
    levels: HashMap<u32, u8>,
    disabled: HashMap<u32, bool>,
    /// Superweapon timers: whether EVA announced each one ready (`m_evaReadyPlayed`).
    ready: HashMap<(u32, String), bool>,
}
impl Triggers {
    pub fn load(catalog: &Catalog, templates: &[rgenerals_sim::objects::ThingTemplate]) -> Self {
        let things = Things::build(catalog).ok();
        let weapon = |name: &str| {
            let blocks = catalog.definitions("Weapon", name);
            let fields = blocks.last().map(|b| b.fields.as_slice()).unwrap_or(&[]);
            Fire {
                sound: sound(last(fields, "FireSound")),
                loop_frames: match last(fields, "FireSoundLoopTime") {
                    Some(Value::UInt(f)) => *f,
                    _ => 0,
                },
            }
        };
        let mut fields = vec![];
        let mut silent = vec![];
        let mut contain = vec![];
        let mut modules = vec![];
        let mut per_unit = vec![];
        let mut initiates = vec![];
        let mut fire = vec![];
        let mut on_radar = vec![];
        let mut stealth_eva = vec![];
        for t in templates {
            let thing = things.as_ref().and_then(|th| th.get(&t.name));
            // isPriorityVisible: STRUCTURE, UNIT and LOCAL_UNIT_ONLY.
            let priority = thing.and_then(|th| th.field("RadarPriority"));
            on_radar.push(matches!(priority, Some(Value::Index(p)) if *p >= 2));
            fields.push(
                thing
                    .map(|th| {
                        th.fields
                            .iter()
                            .filter(|(k, _)| k.starts_with("Voice") || k.starts_with("Sound"))
                            .filter_map(|(k, v)| Some((k.clone(), sound(Some(v))?)))
                            .collect()
                    })
                    .unwrap_or_default(),
            );
            silent.push(
                thing
                    .map(|th| {
                        th.fields
                            .iter()
                            .filter(|(k, _)| k.starts_with("Voice") || k.starts_with("Sound"))
                            .filter(|(_, v)| {
                                crate::audio::tokens(v)
                                    .first()
                                    .is_some_and(|t| t.eq_ignore_ascii_case("NoSound"))
                            })
                            .map(|(k, _)| k.clone())
                            .collect()
                    })
                    .unwrap_or_default(),
            );
            modules.push(
                thing
                    .map(|th| {
                        th.behaviors
                            .iter()
                            .rev()
                            .flat_map(|m| {
                                m.module.fields.iter().filter_map(|e| {
                                    Some((
                                        (m.module.name.clone(), e.token.clone()),
                                        sound(Some(&e.value))?,
                                    ))
                                })
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
            );
            initiates.push(
                thing
                    .map(|th| {
                        th.behaviors
                            .iter()
                            .filter_map(|m| {
                                let f = &m.module.fields;
                                let power = last(f, "SpecialPowerTemplate")?;
                                let power = crate::audio::tokens(power).first()?.clone();
                                Some((power, sound(last(f, "InitiateSound"))))
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
            );
            // StealthUpdate's EnemyDetectionEvaEvent and OwnDetectionEvaEvent.
            let stealth = thing.and_then(|th| {
                th.behaviors
                    .iter()
                    .find(|m| m.module.name == "StealthUpdate")
            });
            let stealth = stealth.map(|m| m.module.fields.as_slice()).unwrap_or(&[]);
            let eva =
                |field| last(stealth, field).and_then(|v| crate::audio::tokens(v).first().cloned());
            stealth_eva.push((eva("EnemyDetectionEvaEvent"), eva("OwnDetectionEvaEvent")));
            let module = thing.and_then(|th| {
                th.behaviors
                    .iter()
                    .find(|m| m.module.name.ends_with("Contain"))
            });
            let module = module.map(|m| m.module.fields.as_slice()).unwrap_or(&[]);
            contain.push((
                sound(last(module, "EnterSound")),
                sound(last(module, "ExitSound")),
            ));
            per_unit.push(match thing.and_then(|th| th.field("UnitSpecificSounds")) {
                Some(Value::Block { fields, .. }) => fields
                    .iter()
                    .filter_map(|e| Some((e.token.clone(), sound(Some(&e.value))?)))
                    .collect(),
                _ => HashMap::new(),
            });
            fire.push(
                t.weapon_sets
                    .iter()
                    .map(|s| {
                        [0, 1, 2].map(|slot| {
                            s.definitions
                                .as_ref()
                                .and_then(|d| d.slot(slot))
                                .map(|w| weapon(&w.weapon))
                                .unwrap_or_default()
                        })
                    })
                    .collect(),
            );
        }
        let blocks = |kind: &'static str| {
            catalog
                .of_kind(kind)
                .map(|b| (b.name().to_owned(), &b.fields))
                .collect::<Vec<_>>()
        };
        let misc = catalog
            .of_kind("MiscAudio")
            .flat_map(|b| &b.fields)
            .filter_map(|e| Some((e.token.clone(), sound(Some(&e.value))?)))
            .collect();
        let upgrades = blocks("Upgrade")
            .into_iter()
            .map(|(name, f)| {
                let label = last(f, "DisplayName").is_some_and(|v| match v {
                    Value::Str(s) => !s.is_empty(),
                    _ => true,
                });
                let sounds = (
                    label,
                    sound(last(f, "ResearchSound")),
                    sound(last(f, "UnitSpecificSound")),
                );
                (name, sounds)
            })
            .collect();
        let kinds = rgenerals_assets::data::table::names("SpecialPowerMaskType::getBitNames()");
        let powers = blocks("SpecialPower")
            .into_iter()
            .map(|(name, f)| {
                let kind = match last(f, "Enum") {
                    Some(Value::Index(i)) => kinds
                        .and_then(|k| k.get(*i as usize))
                        .map_or(String::new(), |k| (*k).to_owned()),
                    Some(v) => crate::audio::tokens(v).join(""),
                    None => String::new(),
                };
                let power = Power {
                    kind,
                    initiate: sound(last(f, "InitiateSound")),
                    at_location: sound(last(f, "InitiateAtLocationSound")),
                    public_timer: matches!(last(f, "PublicTimer"), Some(Value::Bool(true))),
                };
                (name, power)
            })
            .collect();
        let buttons = blocks("CommandButton")
            .into_iter()
            .filter_map(|(name, f)| Some((name, sound(last(f, "UnitSpecificSound"))?)))
            .collect();
        Triggers {
            fields,
            silent,
            per_unit,
            initiates,
            contain,
            modules,
            module_loops: HashMap::new(),
            fire,
            on_radar,
            stealth_eva,
            events: HashMap::new(),
            looping: HashMap::new(),
            misc,
            upgrades,
            powers,
            buttons,
            statics: HashMap::new(),
            eva: Eva::load(catalog),
            radar: Radar::default(),
            script_radar: 0,
            loaded: false,
            messages: vec![],
            seen: Seen::default(),
            units: HashMap::new(),
            loads: HashMap::new(),
            slides: HashMap::new(),
            map_ambient: Default::default(),
        }
    }
    /// A template field's event: `None` when empty, `Some(None)` for NoSound.
    fn named(&self, template: usize, field: &str) -> Option<Option<String>> {
        if self.silent.get(template).is_some_and(|s| s.contains(field)) {
            return Some(None);
        }
        Some(Some(self.fields.get(template)?.get(field)?.clone()))
    }
    /// A copy of a template field's event played by an object.
    fn once(&self, audio: &mut Audio, world: &World, template: usize, field: &str, id: u32) {
        if let Some(Some(name)) = self.named(template, field) {
            audio.add(&mut Event::object(&name, id), world);
        }
    }
    /// A MiscAudio event.
    fn misc(&self, field: &str) -> Option<Event> {
        self.misc.get(field).map(|n| Event::new(n))
    }
    /// A call site's static event (it keeps its last sound between plays).
    fn statically(
        &mut self,
        audio: &mut Audio,
        world: &World,
        site: &'static str,
        name: &str,
        set: impl FnOnce(&mut Event),
    ) {
        let event = self.statics.entry(site).or_insert_with(|| Event::new(name));
        set(event);
        audio.add(event, world);
    }

    /// The template's sound for a voice, if it has one.
    pub fn sound(&self, template: usize, voice: Voice) -> Option<&str> {
        match voice {
            Voice::Field(f) => self.fields.get(template)?.get(f),
            Voice::PerUnit(f) => self.per_unit.get(template)?.get(f),
        }
        .map(String::as_str)
    }
    /// The template's persistent event for a voice, owned by an object.
    fn play(
        &mut self,
        audio: &mut Audio,
        world: &rgenerals_sim::objects::World,
        template: usize,
        voice: Voice,
        object: u32,
    ) -> Option<u32> {
        let name = self.sound(template, voice)?.to_owned();
        let event = self
            .events
            .entry((template, voice))
            .or_insert_with(|| Event::new(&name));
        event.owner = crate::audio::Owner::Object(object);
        Some(audio.add(event, world))
    }
    /// One client frame's sounds: the logic frames' call sites in order, then what the
    /// client reads (power, money, rank, veterancy, disabled state, superweapon timers)
    /// and EVA.
    pub fn frame(&mut self, audio: &mut Audio, world: &World, p: Pending, local: Option<u32>) {
        for s in p.shots {
            self.shot_fired(audio, world, &s);
        }
        // FiringTracker::update: a looping fire sound stops once the weapon is idle.
        let now = world.tick();
        let mut stop = vec![];
        self.looping.retain(|_, (handle, until)| {
            let done = now >= *until;
            if done {
                stop.push(*handle);
            }
            !done
        });
        for handle in stop {
            audio.remove(handle);
        }
        for notice in p.notices {
            self.notice(audio, world, notice, local);
        }
        for (at, frames) in p.beacon_pulses {
            self.radar.create_for(RADAR_BEACON_PULSE, now, at, frames);
        }
        for (id, sound) in p.trucks {
            self.truck(audio, world, id, sound);
        }
        // The draw module's destructor leaves a powerslide sound playing.
        self.slides.retain(|id, _| world.object(*id).is_some());
        // The scripts' Radar::createEvent calls.
        if let Some(engine) = world.script_engine() {
            if self.loaded {
                self.script_radar = engine.radar_events.len();
            }
            for &(frame, at, kind) in engine.radar_events.iter().skip(self.script_radar) {
                self.radar.create(kind as u8, frame, at);
            }
            self.script_radar = engine.radar_events.len();
        }
        // Radar::update, then W3DRadar::drawEvents' "RadarEvent" the first time a
        // (non-beacon) event draws on the local player's radar.
        self.radar.update(now);
        if local.is_some() && world.radar_on(local) {
            let mut new = 0;
            for e in &mut self.radar.events {
                if e.drawn() && !e.sound_played {
                    new += usize::from(!e.beacon());
                    e.sound_played = true;
                }
            }
            for _ in 0..new {
                audio.add(&mut Event::new("RadarEvent"), world);
            }
        }
        // SoundFXNugget::doFXPos/doFXObj.
        for fx in p.fx {
            let mut event = Event::at(&fx.name, fx.at);
            event.player = fx.player;
            audio.add(&mut event, world);
        }
        self.module_loops.retain(|(id, _), handle| {
            if world.object(*id).is_some() {
                true
            } else {
                audio.remove(*handle);
                false
            }
        });
        self.units(audio, world);
        self.observe(audio, world, local);
        let side = local
            .and_then(|l| world.players()?.player(l))
            .map(|p| p.side.clone());
        let low_power = local.is_some_and(|l| {
            world
                .construction_report()
                .and_then(|r| r.players.get(&l))
                .is_some_and(|p| p.production < p.consumption)
        });
        let local = local.zip(side.as_deref());
        let enabled = world.script_engine().and_then(|e| e.presentation.eva);
        self.eva.set_enabled(enabled != Some(false));
        self.eva.update(audio, world, local, low_power);
    }
    /// The relation word of the superweapon messages: the local player's own, an ally
    /// (NEUTRAL counts as one), else an enemy.
    fn whose(world: &World, local: u32, owner: u32) -> &'static str {
        let relation = world.players().and_then(|r| r.relationship(local, owner));
        if owner == local {
            "OWN"
        } else if relation != Some(Relationship::Enemies) {
            "ALLY"
        } else {
            "ENEMY"
        }
    }
    /// Resolve the event on the template that owned the logic module at the call.
    pub(crate) fn source<'s>(
        &'s self,
        template: usize,
        source: &'s SoundSource,
    ) -> Option<&'s str> {
        match source {
            SoundSource::Field(f) => self.fields.get(template)?.get(*f).map(String::as_str),
            SoundSource::PerUnit(f) => self.per_unit.get(template)?.get(*f).map(String::as_str),
            SoundSource::Misc(f) => self.misc.get(*f).map(String::as_str),
            SoundSource::Named(name) => Some(name.as_str()),
            SoundSource::Module {
                module,
                field,
                require,
            } => {
                let fields = self.modules.get(template)?;
                module.split('|').find_map(|module| {
                    fields
                        .get(&(module.to_string(), require.to_string()))
                        .filter(|s| !s.is_empty())?;
                    fields
                        .get(&(module.to_string(), field.to_string()))
                        .map(String::as_str)
                })
            }
        }
    }
    /// W3DTruckDraw's own copies of the TruckLandingSound and TruckPowerslideSound
    /// UnitSpecificSounds, attached to the truck.
    fn truck(&mut self, audio: &mut Audio, world: &World, id: u32, sound: TruckSound) {
        let Some(o) = world.object(id) else {
            return;
        };
        let field = match sound {
            TruckSound::Landing => "TruckLandingSound",
            TruckSound::Powerslide(_) => "TruckPowerslideSound",
        };
        match sound {
            TruckSound::Powerslide(false) => {
                if let Some(h) = self.slides.remove(&id) {
                    audio.remove(h);
                }
            }
            _ => {
                let Some(name) = self.per_unit.get(o.template).and_then(|u| u.get(field)) else {
                    return;
                };
                let handle = audio.add(&mut Event::object(name, id), world);
                if sound == TruckSound::Powerslide(true) {
                    self.slides.insert(id, handle);
                }
            }
        }
    }
    /// One logic call site.
    fn notice(&mut self, audio: &mut Audio, world: &World, notice: Notice, local: Option<u32>) {
        let frame = world.tick();
        match notice {
            Notice::HelicopterCrash { .. }
            | Notice::Scorch { .. }
            | Notice::SpectreStrafe { .. }
            | Notice::EmpSparks { .. }
            | Notice::RepairWelding { .. }
            | Notice::DeckCatapult { .. }
            | Notice::ClearScenery { .. }
            | Notice::CaptureFlash { .. }
            | Notice::SelectionFlash { .. }
            | Notice::Cash { .. }
            | Notice::RepairComplete { .. }
            | Notice::HealedBurst { .. }
            | Notice::AssistLaser { .. }
            | Notice::HeatVision { .. } => {}
            // MoneyCrateCollide and HealCrateCollide: a copy of the MiscAudio event on
            // the picker.
            Notice::CrateCollected {
                picker,
                sound: Some(field),
                ..
            } => {
                if let Some(name) = self.misc.get(field) {
                    audio.add(&mut Event::object(name, picker), world);
                }
            }
            Notice::CrateCollected { sound: None, .. } => {}
            // onVeterancyLevelChanged: MiscAudio UnitPromoted on the object.
            Notice::LevelGained { object, .. } => {
                if crate::ingame::level_feedback(world, object, local)
                    && let Some(name) = self.misc.get("UnitPromoted")
                {
                    audio.add(&mut Event::object(name, object), world);
                }
            }
            Notice::ObjectSound { object, enable } => {
                self.enable_from_script(audio, world, object, enable);
            }
            Notice::Eva { player, message } => {
                if Some(player) == local {
                    self.eva.set(message);
                }
            }
            Notice::BattlePlan { object, plan } => {
                if let Some(o) = world.object(object) {
                    self.radar.create(RADAR_BATTLE_PLAN, frame, o.position);
                    let last = self.radar.last.unwrap();
                    self.radar.events[last].owner = Some(o.actor.player);
                    // "display a message to *all* users".
                    let field = match plan {
                        1 => "BombardmentMessageLabel",
                        2 => "HoldTheLineMessageLabel",
                        _ => "SearchAndDestroyMessageLabel",
                    };
                    let label = self
                        .modules
                        .get(o.template)
                        .and_then(|m| m.get(&("BattlePlanUpdate".to_owned(), field.to_owned())));
                    if let Some(label) = label {
                        self.messages.push(label.clone());
                    }
                }
            }
            // MSG_PLACE_BEACON: the BeaconPlaced sound and an information event for
            // whoever sees the beacon, EVA's BeaconDetected for its allies; a refusal
            // sounds BeaconPlacementFailed for the placer alone.
            Notice::BeaconPlaced { player, object } => {
                if let Some(o) = world.object(object)
                    && crate::beacon::shown_to(world, local, player)
                {
                    let mut event = Event::at("BeaconPlaced", o.position);
                    event.player = Some(player);
                    audio.add(&mut event, world);
                    self.radar.create(RADAR_INFORMATION, frame, o.position);
                    if local.is_some_and(|l| {
                        world.player_relationship(l, player)
                            == rgenerals_sim::players::Relationship::Allies
                    }) {
                        self.eva.set("BEACONDETECTED");
                    }
                }
            }
            Notice::BeaconRefused {
                player, position, ..
            } => {
                if Some(player) == local {
                    let mut event = Event::at("BeaconPlacementFailed", position);
                    event.player = Some(player);
                    audio.add(&mut event, world);
                }
            }
            Notice::BeaconHidden { .. } => {}
            // OverchargeBehavior::update: the owner's message and information event.
            Notice::Information { object, label } => {
                if let Some(o) = world.object(object)
                    && Some(o.actor.player) == local
                {
                    self.radar.create(RADAR_INFORMATION, frame, o.position);
                    self.messages.push(label.into());
                }
            }
            Notice::StealthDetected { detector, target } => {
                let (Some(d), Some(t), Some(local)) =
                    (world.object(detector), world.object(target), local)
                else {
                    return;
                };
                let (eva_enemy, eva_own) = self
                    .stealth_eva
                    .get(t.template)
                    .cloned()
                    .unwrap_or_default();
                // The detecting player: tryEvent for every discovery (patched for
                // many stealth units), then the sound, message and EVA.
                if d.actor.player == local
                    && self
                        .radar
                        .try_event(RADAR_STEALTH_DISCOVERED, frame, t.position)
                {
                    if let Some(name) = self.misc.get("StealthDiscoveredSound").cloned() {
                        self.statically(audio, world, "discoveredSound", &name, |e| {
                            e.player = Some(local);
                        });
                    }
                    self.messages.push("MESSAGE:StealthDiscovered".into());
                    if let Some(m) = eva_enemy {
                        self.eva.set(&m);
                    }
                }
                // The revealed player: mines and traps only with tryEvent.
                if t.actor.player == local {
                    let t_kind = &world.templates()[t.template];
                    let trap = ["MINE", "BOOBY_TRAP", "DEMOTRAP"]
                        .iter()
                        .any(|k| t_kind.is_kind_of(k));
                    let feedback = if trap {
                        self.radar
                            .try_event(RADAR_STEALTH_NEUTRALIZED, frame, t.position)
                    } else {
                        self.radar
                            .create(RADAR_STEALTH_NEUTRALIZED, frame, t.position);
                        true
                    };
                    if feedback {
                        if let Some(name) = self.misc.get("StealthNeutralizedSound").cloned() {
                            self.statically(audio, world, "neutralizedSound", &name, |e| {
                                e.player = Some(local);
                            });
                        }
                        self.messages.push("MESSAGE:StealthNeutralized".into());
                        if let Some(m) = eva_own {
                            self.eva.set(&m);
                        }
                    }
                }
            }
            Notice::Infiltration {
                target,
                player,
                radar_data,
            } => {
                // Radar::tryInfiltrationEvent: only against the local player.
                let Some(t) = world.object(target) else {
                    return;
                };
                if Some(player) != local || (radar_data && !self.on_radar[t.template]) {
                    return;
                }
                self.radar.create(RADAR_INFILTRATION, frame, t.position);
                self.messages.push("RADAR:Infiltration".into());
                if let Some(name) = self.misc.get("RadarNotifyInfiltrationSound").cloned() {
                    self.statically(audio, world, "infiltrationWarningSound", &name, |e| {
                        e.player = local;
                    });
                }
            }
            // StealthDetectorUpdate: PingSound, or LoudPingSound when it found someone,
            // for a detector the local player sees at least partly and that is not
            // another player's stealthed object.
            Notice::DetectorPing {
                detector, found, ..
            } => {
                let Some(d) = world.object(detector) else {
                    return;
                };
                if !crate::particles::detector_shown(world, detector, local) {
                    return;
                }
                let field = if found { "LoudPingSound" } else { "PingSound" };
                let source = SoundSource::module("StealthDetectorUpdate", field);
                if let Some(name) = self.source(d.template, &source) {
                    audio.add(&mut Event::object(name, detector), world);
                }
            }
            Notice::Sound {
                object,
                template,
                source,
                at,
                player,
                volume,
            } => {
                if let Some(name) = self.source(template, &source) {
                    let mut e =
                        at.map_or_else(|| Event::object(name, object), |p| Event::at(name, p));
                    e.player = player;
                    if let Some(v) = volume {
                        e.set_volume(v.max(0.0));
                    }
                    audio.add(&mut e, world);
                }
            }
            Notice::LocalSound {
                object,
                template,
                source,
                owner,
            } => {
                if local == Some(owner)
                    && let Some(name) = self.source(template, &source)
                {
                    audio.add(&mut Event::object(name, object), world);
                }
            }
            Notice::Loop {
                object,
                template,
                source,
                on,
            } => {
                let key = (object, source);
                if let Some(handle) = self.module_loops.remove(&key) {
                    audio.remove(handle);
                }
                if on && let Some(name) = self.source(template, &key.1) {
                    let mut e = Event::object(name, object);
                    // This original sound belongs to the moving orbital laser drawable.
                    if matches!(
                        key.1,
                        SoundSource::Module {
                            field: "GroundAnnihilationSoundLoop",
                            ..
                        }
                    ) {
                        e.owner = Owner::Beam(object);
                    }
                    let handle = audio.add(&mut e, world);
                    self.module_loops.insert(key, handle);
                }
            }
            Notice::Produced { object, first } => {
                let Some(o) = world.object(object) else {
                    return;
                };
                // ProductionUpdate::update: VoiceCreated, then the first object's
                // UnitSpecificSounds VoiceCreate.
                let template = o.template;
                self.play(audio, world, template, Voice::Field("VoiceCreated"), object);
                if first {
                    let v = Voice::PerUnit("VoiceCreate");
                    self.play(audio, world, template, v, object);
                }
            }
            Notice::Damaged {
                template,
                player,
                position,
                source_player,
                damage_type,
                died,
                self_inflicted,
                ..
            } => {
                use rgenerals_sim::damage_types::DamageType;
                if Some(player) != local {
                    return;
                }
                let t = &world.templates()[template];
                // Object::onDie: isLocallyControlled and not self-inflicted.
                if died && !self_inflicted {
                    if t.is_kind_of("STRUCTURE") && t.is_kind_of("MP_COUNT_FOR_VICTORY") {
                        self.eva.set("BuildingLost");
                    } else if t.is_kind_of("INFANTRY") || t.is_kind_of("VEHICLE") {
                        self.eva.set("UnitLost");
                        self.radar.try_event(RADAR_FAKE, frame, position);
                    }
                }
                // Object::attemptDamage: actual damage from another player to an
                // object with radar data.
                if !matches!(damage_type, DamageType::Penalty | DamageType::Healing)
                    && source_player != Some(player)
                    && self.on_radar.get(template).copied().unwrap_or(false)
                {
                    self.under_attack(audio, world, template, position, local);
                }
            }
            Notice::UpgradeComplete { object, upgrade } => {
                let Some(o) = world.object(object) else {
                    return;
                };
                let (label, research, unit) =
                    self.upgrades.get(&upgrade).cloned().unwrap_or_default();
                if Some(o.actor.player) != local || !label {
                    return;
                }
                self.radar.create(RADAR_UPGRADE, frame, o.position);
                if let Some(name) = research.filter(|n| audio.bank.info(n).is_some()) {
                    audio.add(&mut Event::object(&name, object), world);
                } else {
                    self.eva.set("UpgradeComplete");
                }
                if let Some(name) = unit {
                    audio.add(&mut Event::object(&name, object), world);
                }
            }
            Notice::StructureComplete { object, builder } => {
                let (Some(o), Some(local)) = (world.object(object), local) else {
                    return;
                };
                // DozerAIUpdate's build state: the local dozer's VoiceTaskComplete and
                // a construction radar event.
                if let Some(d) = world.object(builder)
                    && d.actor.player == local
                {
                    self.once(audio, world, d.template, "VoiceTaskComplete", builder);
                    self.radar.create(RADAR_CONSTRUCTION, frame, o.position);
                }
                let whose = Self::whose(world, local, o.actor.player);
                // onStructureConstructionComplete: each superweapon family once.
                let families: Vec<&str> = world
                    .special_powers_of(object)
                    .filter_map(|p| self.powers.get(p)?.superweapon())
                    .collect();
                for family in ["PARTICLECANNON", "NUKE", "SCUDSTORM"] {
                    if families.contains(&family) {
                        self.eva
                            .set(&format!("SUPERWEAPONDETECTED_{whose}_{family}"));
                    }
                }
            }
            Notice::PowerTriggered {
                object,
                power,
                location,
            } => {
                let Some(o) = world.object(object) else {
                    return;
                };
                let player = o.actor.player;
                let Some(p) = self.powers.get(&power).cloned() else {
                    return;
                };
                if let (Some(local), Some(family)) = (local, p.launched()) {
                    let whose = Self::whose(world, local, player);
                    self.eva
                        .set(&format!("SUPERWEAPONLAUNCHED_{whose}_{family}"));
                }
                if let Some(name) = p.initiate {
                    audio.add(&mut Event::object(&name, object), world);
                }
                if let (Some(name), Some(at)) = (p.at_location, location) {
                    let mut event = Event::at(&name, at);
                    event.player = Some(player);
                    audio.add(&mut event, world);
                }
            }
            Notice::DamageState { object, state } => {
                // ActiveBody::attemptDamage: SoundOnDamaged / SoundOnReallyDamaged.
                let Some(o) = world.object(object) else {
                    return;
                };
                let field = match state {
                    BodyDamage::Damaged => "SoundOnDamaged",
                    BodyDamage::ReallyDamaged => "SoundOnReallyDamaged",
                    _ => return,
                };
                self.once(audio, world, o.template, field, object);
            }
            Notice::Fear {
                object,
                position,
                player,
            } => {
                let Some(o) = world.object(object) else {
                    return;
                };
                if let Some(Some(name)) = self.named(o.template, "VoiceFear") {
                    let mut e = Event::at(&name, position);
                    e.player = Some(player);
                    audio.add(&mut e, world);
                }
            }
            Notice::Contained {
                container,
                rider: _,
                sounds,
            } => {
                let Some(c) = world.object(container) else {
                    return;
                };
                if !sounds {
                    return;
                }
                let template = c.template;
                // OpenContain::onContaining, then doLoadSound once a frame.
                self.once(audio, world, template, "SoundEnter", container);
                let last = &mut self.loads.entry(container).or_default().0;
                if *last != Some(frame) {
                    *last = Some(frame);
                    if let Some(name) = self.contain.get(template).and_then(|c| c.0.clone()) {
                        audio.add(&mut Event::object(&name, container), world);
                    }
                }
            }
            Notice::Removed { container, rider } => {
                let Some(c) = world.object(container) else {
                    return;
                };
                let template = c.template;
                // doUnloadSound once a frame, then OpenContain::onRemoving.
                let last = &mut self.loads.entry(container).or_default().1;
                if *last != Some(frame) {
                    *last = Some(frame);
                    if let Some(name) = self.contain.get(template).and_then(|c| c.1.clone()) {
                        audio.add(&mut Event::object(&name, container), world);
                    }
                }
                self.once(audio, world, template, "SoundExit", container);
                if let Some(r) = world.object(rider) {
                    self.once(audio, world, r.template, "SoundFallingFromPlane", rider);
                }
            }
            Notice::RallyPoint {
                object,
                position,
                set,
            } => {
                let Some(o) = world.object(object) else {
                    return;
                };
                let player = o.actor.player;
                if Some(player) != local {
                    return;
                }
                if set {
                    self.statically(audio, world, "rallyPointSet", "RallyPointSet", |e| {
                        e.owner = Owner::Position(position);
                        e.player = Some(player);
                    });
                } else {
                    let name = "UnableToSetRallyPoint";
                    self.statically(audio, world, "rallyNotSet", name, |e| {
                        e.owner = Owner::Position(position);
                    });
                }
            }
        }
    }
    /// `Radar::tryUnderAttackEvent` for a local object.
    fn under_attack(
        &mut self,
        audio: &mut Audio,
        world: &World,
        template: usize,
        position: [f32; 3],
        local: Option<u32>,
    ) {
        if !self
            .radar
            .try_event(RADAR_UNDER_ATTACK, world.tick(), position)
        {
            return;
        }
        self.radar.trigger_glow();
        let t = &world.templates()[template];
        let structure = "RadarNotifyStructureUnderAttackSound";
        if t.is_kind_of("INFANTRY") || t.is_kind_of("VEHICLE") {
            // The original plays the structure sound for units other than harvesters.
            let (field, label) = if t.is_kind_of("HARVESTER") {
                (
                    "RadarNotifyHarvesterUnderAttackSound",
                    "RADAR:HarvesterUnderAttack",
                )
            } else {
                (structure, "RADAR:UnitUnderAttack")
            };
            self.messages.push(label.into());
            if let Some(mut e) = self.misc(field) {
                e.player = local;
                audio.add(&mut e, world);
            }
            return;
        }
        let site = if t.is_kind_of("STRUCTURE") && t.is_kind_of("MP_COUNT_FOR_VICTORY") {
            self.eva.set("BaseUnderAttack");
            self.messages.push("RADAR:StructureUnderAttack".into());
            "structureAttackSound"
        } else {
            self.messages.push("RADAR:UnderAttack".into());
            "underAttackSound"
        };
        if let Some(name) = self.misc.get(structure).cloned() {
            self.statically(audio, world, site, &name, |e| e.player = local);
        }
    }
    /// `Drawable::startAmbientSound(dt)`: the damage state's ambient sound, else the
    /// pristine one for DAMAGED/REALLY_DAMAGED; a global or critical sound always
    /// starts, any other only within its maximum range of the microphone.
    #[allow(clippy::too_many_arguments)]
    fn start_ambient(
        &self,
        audio: &mut Audio,
        world: &World,
        u: &mut Unit,
        id: u32,
        template: usize,
        state: BodyDamage,
        only_permanent: bool,
    ) {
        if let Some(h) = u.handle.take() {
            audio.remove(h);
        }
        // A customized sound replaces every state's but RUBBLE's.
        if state != BodyDamage::Rubble {
            match &u.custom {
                Custom::Off => return,
                Custom::Info(info) => {
                    let info = info.clone();
                    u.ambient = Some(info.name.clone());
                    let event = Event::object(&info.name, id).with_info(info.clone());
                    self.play_ambient(audio, world, u, id, &info, event, only_permanent);
                    return;
                }
                Custom::None => {}
            }
        }
        let field = match state {
            BodyDamage::Pristine => "SoundAmbient",
            BodyDamage::Damaged => "SoundAmbientDamaged",
            BodyDamage::ReallyDamaged => "SoundAmbientReallyDamaged",
            BodyDamage::Rubble => "SoundAmbientRubble",
        };
        let chosen = match self.named(template, field) {
            None if matches!(state, BodyDamage::Damaged | BodyDamage::ReallyDamaged) => {
                self.named(template, "SoundAmbient")
            }
            chosen => chosen,
        };
        let Some(chosen) = chosen else {
            return;
        };
        let Some(name) = chosen else {
            u.ambient = Some("NoSound".into());
            return;
        };
        let Some(info) = audio.bank.info(&name).cloned() else {
            // The missing-sound DEBUG_CRASH path drops m_ambientSound.
            u.ambient = None;
            return;
        };
        u.ambient = Some(name.clone());
        self.play_ambient(
            audio,
            world,
            u,
            id,
            &info,
            Event::object(&name, id),
            only_permanent,
        );
    }
    /// `Drawable::enableAmbientSoundFromScript`: no check against the current flag, so
    /// enabling replays a one-shot sound. Enabling starts the sound if the logic allows
    /// it; disabling stops it. A named sound that is not playing then restarts when it
    /// loops forever (or has no info).
    fn enable_from_script(&mut self, audio: &mut Audio, world: &World, id: u32, enable: bool) {
        let (Some(o), Some(mut u)) = (world.object(id), self.units.remove(&id)) else {
            return;
        };
        let template = o.template;
        let state = world.body_damage(id).unwrap_or(BodyDamage::Pristine);
        u.script_enabled = enable;
        if enable {
            if u.enabled {
                self.start_ambient(audio, world, &mut u, id, template, state, false);
            }
        } else if let Some(h) = u.handle.take() {
            audio.remove(h);
        }
        let playing = u.handle.is_some_and(|h| audio.is_playing(h));
        if u.enabled
            && u.script_enabled
            && let Some(name) = u.ambient.clone()
            && !playing
        {
            let info = match &u.custom {
                Custom::Info(i) => Some(i.clone()),
                _ => audio.bank.info(&name).cloned(),
            };
            if info.is_none_or(|i| permanent(&i)) {
                self.start_ambient(audio, world, &mut u, id, template, state, false);
            }
        }
        self.units.insert(id, u);
    }
    /// startAmbientSound's play: permanent sounds only when asked, GLOBAL or CRITICAL
    /// always, others within MaxRange of the microphone.
    #[allow(clippy::too_many_arguments)]
    fn play_ambient(
        &self,
        audio: &mut Audio,
        world: &World,
        u: &mut Unit,
        id: u32,
        info: &crate::audio::Info,
        mut event: Event,
        only_permanent: bool,
    ) {
        if only_permanent && !permanent(info) {
            return;
        }
        let near = world.object(id).is_some_and(|o| {
            let l = audio.listener_position();
            let d: f32 = (0..3).map(|i| (o.position[i] - l[i]).powi(2)).sum();
            d < info.max_range * info.max_range
        });
        if info.has_type(crate::audio::ST_GLOBAL)
            || info.priority == crate::audio::AP_CRITICAL
            || near
        {
            u.handle = Some(audio.add(&mut event, world));
        }
    }
    /// `updateObjValuesFromMapProperties`' sound half for a map object: its custom
    /// ambient info (`setCustomSoundAmbientOff` or a DynamicAudioEventInfo renamed per
    /// drawable, as `mangleCustomAudioName` does) and `m_ambientSoundEnabledFromScript`.
    /// MinVolume is not modelled by the mixer.
    fn map_custom(&self, audio: &Audio, id: u32, template: usize) -> (Custom, bool) {
        let Some(m) = self.map_ambient.get(&id) else {
            return (Custom::None, true);
        };
        let base = || {
            self.named(template, "SoundAmbient")
                .flatten()
                .and_then(|n| audio.bank.info(&n).cloned())
        };
        let (mut exists, mut enabled) = (m.enabled.is_some(), m.enabled.unwrap_or(false));
        let (mut info, mut modified, mut off) = (None, false, false);
        match m.sound.as_deref() {
            Some("") => {
                off = true;
                exists = true;
                enabled = false;
            }
            Some(name) => {
                if let Some(i) = audio.bank.info(name) {
                    info = Some((**i).clone());
                    modified = true;
                }
            }
            None => {}
        }
        if !off && m.customized {
            if info.is_none() {
                info = base().map(|i| (*i).clone());
            }
            if let Some(i) = &mut info {
                if let Some(looping) = m.looping {
                    if looping {
                        i.control |= crate::audio::AC_LOOP;
                    } else {
                        i.control &= !crate::audio::AC_LOOP;
                    }
                    modified = true;
                }
                if let Some(count) = m.loop_count
                    && i.control & crate::audio::AC_LOOP != 0
                {
                    i.loop_count = count;
                    modified = true;
                }
                modified |= m.min_volume.is_some();
                if let Some(v) = m.volume {
                    i.volume = v;
                    modified = true;
                }
                if let Some(v) = m.min_range {
                    i.min_range = v;
                    modified = true;
                }
                if let Some(v) = m.max_range {
                    i.max_range = v;
                    modified = true;
                }
                if let Some(p) = m.priority {
                    i.priority = p as u8;
                    modified = true;
                }
            }
        }
        if !exists {
            // Permanently looping sounds start enabled, one-shot sounds disabled.
            if let Some(i) = &info {
                (exists, enabled) = (true, permanent(i));
            } else if let Some(i) = base() {
                (exists, enabled) = (true, permanent(&i));
            }
        }
        let custom = match info {
            _ if off => Custom::Off,
            Some(mut i) if modified => {
                i.name = format!(" CUSTOM {id} {}", i.name);
                Custom::Info(std::sync::Arc::new(i))
            }
            _ => Custom::None,
        };
        (custom, !exists || enabled)
    }
    /// Each object's ongoing sounds: the drawable's ambient sound (created, damage
    /// state changes, JetAIUpdate's engines and Drawable::update's restart of a
    /// permanent sound), AIInternalMoveToState's move sounds, TurretAI's rotation
    /// sound and the jet landing's wheel screech.
    fn units(&mut self, audio: &mut Audio, world: &World) {
        let mut units = std::mem::take(&mut self.units);
        let mut seen = HashMap::new();
        for o in world.objects() {
            let (id, template) = (o.actor.id, o.template);
            let mut u = units.remove(&id).unwrap_or(Unit {
                enabled: true,
                ..Unit::default()
            });
            let s = world.sounding(id).unwrap_or_default();
            let state = world.body_damage(id).unwrap_or(BodyDamage::Pristine);
            let enabled = s.engines.unwrap_or(true);
            if u.state.is_none() {
                // Drawable's constructor or onLevelStart, after the map's customization.
                (u.custom, u.script_enabled) = self.map_custom(audio, id, template);
                if u.script_enabled {
                    self.start_ambient(audio, world, &mut u, id, template, state, false);
                }
            } else if u.state != Some(state) {
                // reactToBodyDamageStateChange ignores the enabled flags.
                self.start_ambient(audio, world, &mut u, id, template, state, false);
            } else if enabled && u.enabled && u.script_enabled {
                let playing = u.handle.is_some_and(|h| audio.is_playing(h));
                if u.ambient.is_some() && !playing {
                    self.start_ambient(audio, world, &mut u, id, template, state, true);
                }
            }
            u.state = Some(state);
            if enabled != u.enabled {
                u.enabled = enabled;
                if enabled && u.script_enabled {
                    self.start_ambient(audio, world, &mut u, id, template, state, false);
                } else if let Some(h) = u.handle.take() {
                    audio.remove(h);
                }
            }
            if s.move_sounds != u.move_sounds {
                u.move_sounds = s.move_sounds;
                if let Some(h) = u.move_loop.take() {
                    audio.remove(h);
                }
                let (start, looped) = if state > BodyDamage::Damaged {
                    ("SoundMoveStartDamaged", "SoundMoveLoopDamaged")
                } else {
                    ("SoundMoveStart", "SoundMoveLoop")
                };
                match self.named(template, start) {
                    Some(Some(name)) => {
                        audio.add(&mut Event::object(&name, id), world);
                    }
                    Some(None) => {}
                    None => {
                        if let Some(Some(name)) = self.named(template, looped) {
                            u.move_loop = Some(audio.add(&mut Event::object(&name, id), world));
                        }
                    }
                }
            }
            if !s.moving
                && let Some(h) = u.move_loop.take()
            {
                audio.remove(h);
            }
            let turning = u.turret.is_some_and(|h| audio.is_playing(h));
            if s.turret && !turning {
                if let Some(name) = self.sound(template, Voice::PerUnit("TurretMoveLoop")) {
                    u.turret = Some(audio.add(&mut Event::object(name, id), world));
                }
            } else if !s.turret
                && turning
                && let Some(h) = u.turret.take()
            {
                audio.remove(h);
            }
            // MissileLauncherBuildingUpdate: DOOR_OPEN starts the idle sound unless
            // it plays; every other state removes it.
            match (world.launcher_idle_audio(id), u.door) {
                (Some(name), None) => {
                    u.door = Some(audio.add(&mut Event::object(&name, id), world));
                }
                (None, Some(h)) => {
                    audio.remove(h);
                    u.door = None;
                }
                _ => {}
            }
            match s.landing {
                Some(true) if !u.screeched => {
                    u.screeched = true;
                    if let Some(mut e) = self.misc("AircraftWheelScreech") {
                        e.owner = Owner::Position(o.position);
                        audio.add(&mut e, world);
                    }
                }
                None => u.screeched = false,
                _ => {}
            }
            seen.insert(id, u);
        }
        // Destroyed objects: Drawable's destructor, AIInternalMoveToState::onExit and
        // TurretAI's destructor stop their sounds.
        for u in units.into_values() {
            for h in [u.handle, u.move_loop, u.turret, u.door]
                .into_iter()
                .flatten()
            {
                audio.remove(h);
            }
        }
        self.units = seen;
        self.loads.retain(|id, _| world.object(*id).is_some());
    }
    /// The client's reads each frame and the sounds of their edges.
    fn observe(&mut self, audio: &mut Audio, world: &World, local: Option<u32>) {
        let frame = world.tick();
        let loaded = std::mem::take(&mut self.loaded);
        if let Some(local) = local {
            // Money::deposit/withdraw: the local player's balance going up or down.
            let money = world
                .construction_report()
                .and_then(|r| r.players.get(&local))
                .map(|p| p.money);
            if let (Some(old), Some(new)) = (self.seen.money, money)
                && old != new
            {
                let field = if new > old {
                    "MoneyDepositSound"
                } else {
                    "MoneyWithdrawSound"
                };
                if let Some(mut e) = self.misc(field) {
                    e.player = Some(local);
                    audio.add(&mut e, world);
                }
            }
            self.seen.money = money;
            // Player::addRadar/removeRadar/disableRadar/enableRadar: the local player's
            // radar edge (okToPlayRadarEdgeSound: not on frame 0 or once defeated).
            let radar = world.has_radar(local);
            if self.seen.radar.is_some_and(|old| old != radar)
                && frame > 0
                && !world.player_defeated(local)
            {
                let field = if radar {
                    "RadarNotifyOnlineSound"
                } else {
                    "RadarNotifyOfflineSound"
                };
                if let Some(mut e) = self.misc(field) {
                    e.player = Some(local);
                    audio.add(&mut e, world);
                }
            }
            self.seen.radar = Some(radar);
            // Player::setRankLevel: the local general's new rank.
            let rank = world.rank_of(local).map(|r| r.level);
            if self.seen.rank.is_some() && rank != self.seen.rank {
                self.eva.set("GeneralLevelUp");
            }
            self.seen.rank = rank;
        }
        let construction = world.construction_report();
        let mut levels = HashMap::new();
        let mut disabled = HashMap::new();
        for o in world.objects() {
            let id = o.actor.id;
            let t = &world.templates()[o.template];
            // Object::onVeterancyLevelChanged: UnitPromoted for a level gained.
            let level = world.veterancy_of(id).map_or(0, |v| v.1);
            let old =
                (self.seen.levels.get(&id).copied()).unwrap_or(if loaded { level } else { 0 });
            if level > old
                && !t.is_kind_of("IGNORED_IN_GUI")
                && let Some(mut e) = self.misc("UnitPromoted")
            {
                e.owner = Owner::Object(id);
                audio.add(&mut e, world);
            }
            levels.insert(id, level);
            // Object::setDisabled/clearDisabled for power, EMP, subdual or hacking.
            let d = o.disabled_types(frame);
            let now = d.underpowered || d.emp || d.subdued || d.hacked;
            let was = (self.seen.disabled.get(&id).copied()).unwrap_or(loaded && now);
            let kind = if t.is_kind_of("STRUCTURE") {
                Some("Building")
            } else if t.is_kind_of("VEHICLE") {
                Some("Vehicle")
            } else {
                None
            };
            if now != was
                && let Some(kind) = kind
            {
                let field = format!("{kind}{}", if now { "Disabled" } else { "Reenabled" });
                if let Some(mut e) = self.misc(&field) {
                    e.owner = Owner::Position(o.position);
                    audio.add(&mut e, world);
                }
            }
            disabled.insert(id, now);
            // InGameUI's superweapon timers: EVA once a public timer turns ready.
            let built = !construction
                .and_then(|r| r.sites.get(&id))
                .is_some_and(|s| s.under_construction);
            if !t.is_kind_of("STRUCTURE") || !built {
                continue;
            }
            for power in world.special_powers_of(id) {
                let Some(p) = self.powers.get(power).filter(|p| p.public_timer) else {
                    continue;
                };
                let Some((ready, _)) = world.special_power_status(id, power) else {
                    continue;
                };
                let played = self.seen.ready.entry((id, power.to_owned())).or_default();
                *played |= loaded && ready;
                if ready && !*played {
                    if frame > 0
                        && let (Some(local), Some(family)) = (local, p.superweapon())
                    {
                        let whose = Self::whose(world, local, o.actor.player);
                        self.eva.set(&format!("SUPERWEAPONREADY_{whose}_{family}"));
                    }
                    *played = true;
                } else if !ready {
                    *played = false;
                }
            }
        }
        self.seen.levels = levels;
        self.seen.disabled = disabled;
    }
    /// An interface sound of the local player (button clicks).
    pub fn ui(&mut self, audio: &mut Audio, world: &World, name: &str, local: Option<u32>) {
        let mut e = Event::new(name);
        e.player = local;
        audio.add(&mut e, world);
    }
    /// A MiscAudio event played as is (CommandXlat's AllCheerSound).
    pub fn misc_ui(&mut self, audio: &mut Audio, world: &World, field: &str) {
        if let Some(mut e) = self.misc(field) {
            audio.add(&mut e, world);
        }
    }
    /// A refused placement: the builder's VoiceNoBuild, then PlaceEventTranslator's
    /// static NoCanDoSound.
    pub fn no_build(&mut self, audio: &mut Audio, world: &World, builder: u32) {
        if let Some(o) = world.object(builder) {
            let template = o.template;
            self.play(
                audio,
                world,
                template,
                Voice::PerUnit("VoiceNoBuild"),
                builder,
            );
        }
        self.statically(audio, world, "noCanDoSound", "NoCanDoSound", |_| {});
    }
    /// A command button's UnitSpecificSound (`processCommandUI`).
    pub fn button(&mut self, audio: &mut Audio, world: &World, name: &str, local: Option<u32>) {
        if let Some(sound) = self.buttons.get(name).cloned() {
            self.ui(audio, world, &sound, local);
        }
    }
    /// `FiringTracker::shotFired`.
    fn shot_fired(&mut self, audio: &mut Audio, world: &rgenerals_sim::objects::World, s: &Shot) {
        let Some(fire) = self
            .fire
            .get(s.template)
            .and_then(|sets| sets.get(s.set))
            .map(|slots| slots[s.slot.min(2)].clone())
        else {
            return;
        };
        let Some(name) = fire.sound else {
            return;
        };
        let mut event = Event::object(&name, s.source);
        if fire.loop_frames != 0 {
            let playing = self.looping.get(&s.source).copied();
            let handle = match playing {
                Some((handle, _)) if audio.is_playing(handle) => handle,
                _ => audio.add(&mut event, world),
            };
            self.looping
                .insert(s.source, (handle, s.tick + fire.loop_frames));
        } else {
            audio.add(&mut event, world);
            self.looping.remove(&s.source);
        }
    }
    /// `pickAndPlayUnitVoiceResponse` (CommandXlat) for a command the local player
    /// gave `objects`: the chosen object speaks, and a car bomb adds MiscAudio's
    /// TerroristInCar voice. `waypoint`: the Alt waypoint mode.
    pub fn respond(
        &mut self,
        audio: &mut Audio,
        world: &World,
        objects: &[u32],
        message: &rgenerals_sim::objects::Message,
        waypoint: bool,
    ) {
        use rgenerals_sim::objects::Message as M;
        let Some((id, template, sound)) = self.response(world, objects, message, waypoint) else {
            return;
        };
        match sound {
            Response::Voice(voice) => {
                self.play(audio, world, template, voice, id);
            }
            Response::Initiate(Some(name)) => {
                audio.add(&mut Event::object(&name, id), world);
            }
            Response::Initiate(None) => {}
        }
        if world.car_bomb(id) {
            let field = match message {
                M::DoForceAttackGround { .. }
                | M::DoForceAttackObject { .. }
                | M::DoAttackObject { .. } => "TerroristInCarAttackVoice",
                M::DoMoveTo { .. }
                | M::DoSalvage { .. }
                | M::AddWaypoint { .. }
                | M::DoAttackMoveTo { .. }
                | M::GetRepaired { .. }
                | M::GetHealed { .. } => "TerroristInCarMoveVoice",
                M::CreateSelectedGroup { .. } => "TerroristInCarSelectVoice",
                _ => return,
            };
            if let Some(mut event) = self.misc(field) {
                event.owner = crate::audio::Owner::Object(id);
                audio.add(&mut event, world);
            }
        }
    }
    /// The search of `pickAndPlayUnitVoiceResponse`: each object in turn may set the
    /// response or raise a default one (a move becomes a worker's upgraded move); a
    /// definite response stops the search. In waypoint mode units already on the
    /// move keep quiet. Returns the speaker, its template and the response.
    fn response(
        &self,
        world: &World,
        objects: &[u32],
        message: &rgenerals_sim::objects::Message,
        waypoint: bool,
    ) -> Option<(u32, usize, Response)> {
        use Response as Sound;
        use rgenerals_sim::damage_types::DamageType;
        use rgenerals_sim::objects::Message as M;
        let mut chosen: Option<(u32, usize, Sound)> = None;
        for &id in objects {
            let Some(o) = world.object(id) else {
                continue;
            };
            let t = &world.templates()[o.template];
            if t.is_kind_of("IGNORED_IN_GUI") {
                continue;
            }
            let template = o.template;
            let voice = |v| Some((id, template, Sound::Voice(v)));
            let has = |name: &'static str| self.sound(template, Voice::PerUnit(name)).is_some();
            let mut skip = true;
            match message {
                M::CreateSelectedGroup { .. } => chosen = voice(Voice::Field("VoiceSelect")),
                M::Dock { .. } => chosen = voice(Voice::PerUnit("VoiceSupply")),
                M::Evacuate => chosen = voice(Voice::PerUnit("VoiceUnload")),
                M::DoRepair { .. } => chosen = voice(Voice::PerUnit("VoiceRepair")),
                M::CombatDrop { .. } => chosen = voice(Voice::PerUnit("VoiceCombatDrop")),
                M::Enter { target } => {
                    let to = *target;
                    let kind = |k| {
                        world
                            .object(to)
                            .is_some_and(|x| world.templates()[x.template].is_kind_of(k))
                    };
                    let name = if kind("HEAL_PAD") {
                        "VoiceGetHealed"
                    } else if kind("STRUCTURE") {
                        if world.objects_hostile(id, to) {
                            "VoiceEnterHostile"
                        } else {
                            "VoiceGarrison"
                        }
                    } else if world.object(to).is_some() && !world.objects_allied(id, to) {
                        "VoiceEnterHostile"
                    } else {
                        "VoiceEnter"
                    };
                    chosen = voice(Voice::PerUnit(name));
                }
                M::DoMoveTo { .. }
                | M::DoSalvage { .. }
                | M::AddWaypoint { .. }
                | M::DoAttackMoveTo { .. }
                | M::GetRepaired { .. }
                | M::GetHealed { .. } => {
                    skip = false;
                    let Some(ai) = o.ai() else {
                        continue;
                    };
                    if waypoint && ai.effectively_moving() {
                        continue;
                    }
                    if chosen.is_none() {
                        chosen = voice(Voice::Field("VoiceMove"));
                    }
                    if matches!(message, M::DoSalvage { .. }) && has("VoiceSalvage") {
                        chosen = voice(Voice::PerUnit("VoiceSalvage"));
                        skip = true;
                    }
                    // Workers (INFANTRY, DOZER and HARVESTER) with the Worker Shoes.
                    let shoes = world
                        .upgrades_of(o.actor.player)
                        .is_some_and(|u| u.completed.contains("Upgrade_GLAWorkerShoes"));
                    if shoes
                        && ["INFANTRY", "DOZER", "HARVESTER"]
                            .iter()
                            .all(|k| t.is_kind_of(k))
                    {
                        chosen = voice(Voice::PerUnit("VoiceMoveUpgraded"));
                        skip = true;
                    }
                }
                M::DozerConstruct { .. } | M::ResumeConstruction { .. } => {
                    chosen = voice(Voice::PerUnit("VoiceBuildResponse"));
                }
                // An invalid VoiceBombard falls into MSG_SWITCH_WEAPONS without a slot:
                // no voice, and the search still stops.
                M::DoForceAttackGround { .. } => {
                    chosen = has("VoiceBombard")
                        .then(|| voice(Voice::PerUnit("VoiceBombard")))
                        .flatten();
                }
                M::SwitchWeapons { slot } => {
                    let names = [
                        "VoicePrimaryWeaponMode",
                        "VoiceSecondaryWeaponMode",
                        "VoiceTertiaryWeaponMode",
                    ];
                    if let Some(name) = names.get(*slot) {
                        chosen = voice(Voice::PerUnit(name));
                    }
                }
                M::DoAttackObject { .. }
                | M::DoForceAttackObject { .. }
                | M::DoWeaponAtObject { .. } => {
                    skip = false;
                    // PickAndPlayInfo: only a plain attack names its target and
                    // whether it flies; a weapon button names its slot.
                    let (target, air, slot) = match message {
                        M::DoAttackObject { target } => {
                            (Some(*target), world.using_airborne_locomotor(*target), None)
                        }
                        M::DoWeaponAtObject { slot, .. } => (None, false, Some(*slot)),
                        _ => (None, false, None),
                    };
                    let specialty = slot.is_some();
                    if chosen.is_none() {
                        let name = if air { "VoiceAttackAir" } else { "VoiceAttack" };
                        chosen = voice(Voice::Field(name));
                    }
                    let weapon = t
                        .weapons(o.weapon_set)
                        .and_then(|d| d.weapon(slot.unwrap_or(o.current_slot())));
                    match weapon.map(|w| w.damage_type) {
                        Some(DamageType::Surrender) => {
                            let structure = target.and_then(|x| world.object(x)).is_some_and(|x| {
                                world.templates()[x.template].is_kind_of("STRUCTURE")
                            });
                            let name = if structure {
                                "VoiceClearBuilding"
                            } else {
                                "VoiceSubdue"
                            };
                            chosen = voice(Voice::PerUnit(name));
                            skip = true;
                        }
                        Some(DamageType::Disarm) => {
                            chosen = voice(Voice::PerUnit("VoiceDisarm"));
                            skip = true;
                        }
                        Some(DamageType::KillPilot) if specialty => {
                            chosen = voice(Voice::PerUnit("VoiceSnipePilot"));
                            skip = true;
                        }
                        Some(DamageType::Melee) if specialty => {
                            chosen = voice(Voice::PerUnit("VoiceMelee"));
                            skip = true;
                        }
                        _ => {}
                    }
                }
                M::DoWeaponAtLocation { slot, .. } => {
                    skip = false;
                    if chosen.is_none() {
                        chosen = voice(Voice::Field("VoiceAttack"));
                    }
                    let weapon = t.weapons(o.weapon_set).and_then(|d| d.weapon(*slot));
                    match weapon.map(|w| (w.damage_type, w.weapon.as_str())) {
                        Some((DamageType::Disarm, _)) => {
                            chosen = voice(Voice::PerUnit("VoiceDisarm"));
                        }
                        // The toxin sprinkler and the firestorm wall: non-primary only.
                        Some((DamageType::Flame, _)) if *slot != 0 => {
                            chosen = voice(Voice::PerUnit("VoiceFlameLocation"));
                        }
                        Some((DamageType::Poison, _)) if *slot != 0 => {
                            chosen = voice(Voice::PerUnit("VoicePoisonLocation"));
                        }
                        Some((
                            DamageType::Surrender | DamageType::Flame | DamageType::Poison,
                            _,
                        )) => {}
                        Some((_, "ComancheRocketPodWeapon")) => {
                            chosen = voice(Voice::PerUnit("VoiceFireRocketPods"));
                            skip = true;
                        }
                        _ => {}
                    }
                }
                M::DoGuardPosition { .. } | M::DoGuardObject { .. } => {
                    chosen = voice(Voice::Field("VoiceGuard"));
                }
                // findSpecialPowerModuleInterface: the first module of the power's type.
                M::DoSpecialPower { power, .. }
                | M::DoSpecialPowerAtLocation { power, .. }
                | M::DoSpecialPowerAtObject { power, .. } => {
                    let kind = |p: &str| self.powers.get(p).map(|p| p.kind.as_str());
                    let module = self.initiates.get(template).and_then(|m| {
                        m.iter()
                            .find(|(p, _)| kind(p).is_some() && kind(p) == kind(power))
                    });
                    match module {
                        Some((_, sound)) => {
                            chosen = Some((id, template, Sound::Initiate(sound.clone())));
                        }
                        None => skip = false,
                    }
                }
                M::InternetHack => chosen = voice(Voice::PerUnit("VoiceHackInternet")),
                _ => skip = false,
            }
            if skip {
                break;
            }
        }
        chosen
    }
    pub fn reset(&mut self) {
        self.looping.clear();
        self.module_loops.clear();
        self.eva.reset();
        self.radar = Radar::default();
        self.script_radar = 0;
        self.messages.clear();
        self.seen = Seen::default();
        self.units.clear();
        self.loads.clear();
        self.slides.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Synthetic, source-derived: Object::attemptDamage's radar test and
    /// Radar::tryUnderAttackEvent. The local Ranger under fire makes one under-attack
    /// event and one radar sound however many hits land; the original's unparenthesized
    /// distance makes a far event within ten seconds count as close.
    #[test]
    /// Source-derived ControlBar::triggerRadarAttackGlow/updateRadarAttackGlow: the
    /// window starts disabled, flips every 15 frames and is enabled after 150.
    fn radar_attack_glow_flashes_for_five_seconds() {
        let mut radar = Radar::default();
        radar.trigger_glow();
        let lit: Vec<bool> = (0..150)
            .map(|_| {
                let lit = radar.glowing();
                radar.update_glow();
                lit
            })
            .collect();
        assert!(lit[..15].iter().all(|&l| l));
        assert!(lit[15..30].iter().all(|&l| !l));
        assert!(lit[30]);
        assert!(lit[135..].iter().all(|&l| !l));
        assert!(radar.glow.is_none());
    }
    #[test]
    fn under_attack_sounds_follow_the_radar_events() {
        let mut catalog = crate::eva::tests::catalog();
        let ini = "
AudioEvent Attack
  Sounds = tone
  Type = ui player
End
MiscAudio
  RadarNotifyStructureUnderAttackSound = Attack
End
Object AmericaInfantryRanger
  RadarPriority = UNIT
  KindOf = INFANTRY
End
";
        catalog
            .load_file(ini.as_bytes(), "Data/INI/Synthetic2.ini")
            .unwrap();
        let mut player = crate::playback::tests::playback();
        let mut triggers = Triggers::load(&catalog, &player.templates);
        let vfs = rgenerals_assets::vfs::VirtualFileSystem::empty();
        let bank = crate::audio::Bank::load(&catalog);

        let mut audio = crate::audio::tests::toned(&vfs, bank);
        let listener = crate::audio::Listener {
            ground: [0.0; 3],
            camera: [0.0, 0.0, 300.0],
            local: Some(2),
            view: None,
        };
        for _ in 0..60 {
            player.single_step();
        }
        let pending = std::mem::take(&mut player.sounds);
        let hits = pending
            .notices
            .iter()
            .filter(|n| matches!(n, Notice::Damaged { object: 7, .. }))
            .count();
        assert!(hits > 1, "{:?}", pending.notices);
        let world = player.world.core();
        audio.set_local(Some(2));
        triggers.frame(&mut audio, world, pending, Some(2));
        audio.update(world, &listener);
        assert_eq!(audio.playing_2d(), ["Attack"]);
        let attacks = |t: &Triggers| {
            t.radar
                .events
                .iter()
                .filter(|e| e.kind == RADAR_UNDER_ATTACK)
                .count()
        };
        assert_eq!(attacks(&triggers), 1);
        let frame = world.tick();
        let far = [3000.0, 3000.0, 0.0];
        assert!(
            !triggers
                .radar
                .try_event(RADAR_UNDER_ATTACK, frame + 299, far)
        );
        assert!(
            triggers
                .radar
                .try_event(RADAR_UNDER_ATTACK, frame + 300, far)
        );
    }

    /// Synthetic, source-derived: StealthDetectorUpdate's first detection gives the
    /// detecting player a STEALTH_DISCOVERED event (tryEvent, so a second one soon
    /// after is quiet) with its sound and message, and the revealed player a
    /// STEALTH_NEUTRALIZED one; a battle plan's event takes its player's colors.
    #[test]
    fn stealth_detection_and_battle_plans_reach_the_radar() {
        let mut catalog = crate::eva::tests::catalog();
        let ini = "
AudioEvent Found
  Sounds = tone
  Type = ui player
End
AudioEvent Lost
  Sounds = tone
  Type = ui player
End
MiscAudio
  StealthDiscoveredSound = Found
  StealthNeutralizedSound = Lost
End
";
        catalog
            .load_file(ini.as_bytes(), "Data/INI/Synthetic3.ini")
            .unwrap();
        let player = crate::playback::tests::playback();
        let vfs = rgenerals_assets::vfs::VirtualFileSystem::empty();
        let world = player.world.core();
        let detected = Notice::StealthDetected {
            detector: 91,
            target: 7,
        };
        let pending = |notices: Vec<Notice>| Pending {
            notices,
            ..Default::default()
        };
        let kinds = |t: &Triggers| t.radar.events.iter().map(|e| e.kind).collect::<Vec<_>>();
        for local in [1, 2] {
            let mut triggers = Triggers::load(&catalog, &player.templates);
            let mut audio = crate::audio::tests::toned(&vfs, crate::audio::Bank::load(&catalog));
            audio.set_local(Some(local));
            let listener = crate::audio::Listener {
                ground: [0.0; 3],
                camera: [0.0, 0.0, 300.0],
                local: Some(local),
                view: None,
            };
            triggers.frame(
                &mut audio,
                world,
                pending(vec![detected.clone(), detected.clone()]),
                Some(local),
            );
            audio.update(world, &listener);
            if local == 1 {
                assert_eq!(kinds(&triggers), [RADAR_STEALTH_DISCOVERED]);
                assert_eq!(triggers.messages, ["MESSAGE:StealthDiscovered"]);
                assert_eq!(audio.playing_2d(), ["Found"]);
            } else {
                // Not a mine: createEvent each time, and the feedback each time.
                assert_eq!(
                    kinds(&triggers),
                    [RADAR_STEALTH_NEUTRALIZED, RADAR_STEALTH_NEUTRALIZED]
                );
                assert_eq!(triggers.messages[0], "MESSAGE:StealthNeutralized");
                assert!(audio.playing_2d().contains(&"Lost"));
            }
        }
        let mut triggers = Triggers::load(&catalog, &player.templates);
        let mut audio = crate::audio::tests::toned(&vfs, crate::audio::Bank::load(&catalog));
        triggers.frame(
            &mut audio,
            world,
            pending(vec![Notice::BattlePlan { object: 7, plan: 1 }]),
            Some(1),
        );
        let event = triggers.radar.events[0];
        assert_eq!((event.kind, event.owner), (RADAR_BATTLE_PLAN, Some(2)));
        assert_eq!(
            event.colors(|_| [200, 100, 4]),
            [[200, 100, 4, 255], [50, 25, 1, 255]]
        );
    }

    /// Synthetic, source-derived: Radar::createEvent lives four seconds and fades over
    /// the last half; a beacon pulse never becomes the last event Space looks at, and
    /// Radar::update stops drawing an event after its die frame; a save keeps them.
    #[test]
    fn radar_events_expire_and_remember_the_last() {
        let mut radar = Radar::default();
        assert_eq!(radar.last_event(), None);
        radar.create(RADAR_UNDER_ATTACK, 10, [1.0, 2.0, 0.0]);
        radar.create(RADAR_BEACON_PULSE, 11, [5.0, 5.0, 0.0]);
        assert_eq!(radar.last_event(), Some([1.0, 2.0, 0.0]));
        let e = radar.events[0];
        assert_eq!((e.die, e.fade), (130, 115));
        assert!(e.drawn() && !e.beacon());
        assert!(radar.events[1].drawn() && radar.events[1].beacon());
        radar.update(130);
        assert!(radar.events[0].active);
        radar.update(131);
        assert!(!radar.events[0].active);
        assert_eq!(radar.last_event(), Some([1.0, 2.0, 0.0]));
        // CHUNK_Radar: a loaded save keeps the events and the last one.
        let saved: Radar = serde_json::from_value(serde_json::to_value(&radar).unwrap()).unwrap();
        assert_eq!(saved.events, radar.events);
        assert_eq!(saved.last_event(), Some([1.0, 2.0, 0.0]));
    }

    /// Synthetic, source-derived W3DTruckDraw: a landing plays the truck's own copy of
    /// its TruckLandingSound; a powerslide starts TruckPowerslideSound and ending it
    /// removes that sound.
    #[test]
    fn truck_landing_and_powerslide_sounds() {
        let mut catalog = crate::eva::tests::catalog();
        let ini = "
AudioSettings
  SampleCount2D = 16
End
AudioEvent Land
  Sounds = tone
  Type = ui everyone
End
AudioEvent Slide
  Sounds = tone
  Control = loop
  Type = ui everyone
End
Object AmericaInfantryRanger
  UnitSpecificSounds
    TruckLandingSound = Land
    TruckPowerslideSound = Slide
  End
End
";
        catalog
            .load_file(ini.as_bytes(), "Data/INI/Synthetic3.ini")
            .unwrap();
        let player = crate::playback::tests::playback();
        let mut triggers = Triggers::load(&catalog, &player.templates);
        let vfs = rgenerals_assets::vfs::VirtualFileSystem::empty();
        let mut audio = crate::audio::tests::toned(&vfs, crate::audio::Bank::load(&catalog));
        let listener = crate::audio::Listener {
            ground: [0.0; 3],
            camera: [0.0, 0.0, 300.0],
            local: Some(1),
            view: None,
        };
        audio.set_local(Some(1));
        let world = player.world.core();
        let id = world.objects().next().unwrap().actor.id;
        let mut frame = |audio: &mut Audio, trucks: Vec<TruckSound>| {
            let pending = Pending {
                trucks: trucks.into_iter().map(|t| (id, t)).collect(),
                ..Pending::default()
            };
            triggers.frame(audio, world, pending, Some(1));
            audio.update(world, &listener);
            let mut names: Vec<String> =
                audio.playing_2d().into_iter().map(str::to_owned).collect();
            names.sort();
            (names, triggers.slides.get(&id).copied())
        };
        assert_eq!(
            frame(&mut audio, vec![TruckSound::Landing]),
            (vec!["Land".into()], None)
        );
        let (names, slide) = frame(&mut audio, vec![TruckSound::Powerslide(true)]);
        assert!(names.contains(&"Slide".to_owned()), "{names:?}");
        let slide = slide.unwrap();
        assert!(audio.is_playing(slide));
        // removeAudioEvent: the looping clip stops at the end of its current pass.
        assert_eq!(
            frame(&mut audio, vec![TruckSound::Powerslide(false)]).1,
            None
        );
    }

    /// Synthetic, source-derived: Drawable's ambient sound starts with each object;
    /// OpenContain plays the container's SoundEnter per rider but its module
    /// EnterSound once a frame, and neither while load sounds are disabled (a created
    /// payload); ActiveBody's new DAMAGED state plays SoundOnDamaged.
    /// Local integration: Manic Aggression's map objects carry their ambient sound
    /// customization into the prepared game (Tournament Desert's carry none).
    #[test]
    fn stock_map_ambient_customization_is_prepared() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let prepare = |map: &str| {
            rgenerals_scenario::load_value(
                vfs,
                serde_json::json!({
                    "schema_version": 2, "rules": rgenerals_sim::RULES,
                    "seed": 1, "tick_limit": 1,
                    "terrain": {"map": format!("maps/{map}/{map}.map"), "active_boundary": 0},
                    "map_objects": true,
                    "skirmish": {"money": 10000, "players": [
                        {"player": 1, "template": "FactionAmerica", "start": 1},
                        {"player": 2, "template": "FactionAmerica", "start": 2}]},
                    "objects": [], "messages": []
                }),
            )
            .unwrap()
            .map_ambient
        };
        assert!(prepare("tournament desert").is_empty());
        let manic = prepare("manic aggression");
        assert!(
            manic
                .values()
                .any(|a| a.sound.as_deref() == Some("Amb_UrbanChinaCourtyardWallaLoop"))
        );
        assert!(
            manic
                .values()
                .any(|a| a.customized && a.min_range == Some(230.0))
        );
    }

    /// Source-derived (`updateObjValuesFromMapProperties`): one map object switches to a
    /// one-shot sound, which then starts disabled; one customizes its Hum's volume,
    /// playing under its drawable's own name; one turns its ambient sound off.
    #[test]
    fn map_objects_customize_their_ambient_sounds() {
        let mut catalog = crate::eva::tests::catalog();
        let ini = "
AudioSettings
  SampleCount2D = 16
End
AudioEvent Hum
  Sounds = tone
  Control = loop
  Type = ui global everyone
End
AudioEvent Chime
  Sounds = tone
  Type = ui global everyone
End
Object AmericaInfantryRanger
  SoundAmbient = Hum
End
";
        catalog
            .load_file(ini.as_bytes(), "Data/INI/Synthetic3.ini")
            .unwrap();
        let player = crate::playback::tests::playback();
        let mut triggers = Triggers::load(&catalog, &player.templates);
        let ids: Vec<u32> = player.world.core().objects().map(|o| o.actor.id).collect();
        assert_eq!(ids.len(), 3);
        use rgenerals_scenario::map_objects::MapAmbient;
        triggers.map_ambient = [
            (
                ids[0],
                MapAmbient {
                    sound: Some("Chime".into()),
                    ..Default::default()
                },
            ),
            (
                ids[1],
                MapAmbient {
                    customized: true,
                    volume: Some(0.3),
                    ..Default::default()
                },
            ),
            (
                ids[2],
                MapAmbient {
                    sound: Some(String::new()),
                    ..Default::default()
                },
            ),
        ]
        .into();
        let vfs = rgenerals_assets::vfs::VirtualFileSystem::empty();
        let mut audio = crate::audio::tests::toned(&vfs, crate::audio::Bank::load(&catalog));
        let listener = crate::audio::Listener {
            ground: [0.0; 3],
            camera: [0.0, 0.0, 300.0],
            local: Some(1),
            view: None,
        };
        audio.set_local(Some(1));
        let world = player.world.core();
        for _ in 0..2 {
            triggers.frame(&mut audio, world, Pending::default(), Some(1));
            audio.update(world, &listener);
        }
        let names: Vec<&str> = audio.playing_2d();
        assert_eq!(names, [format!(" CUSTOM {} Hum", ids[1])]);
    }

    /// Synthetic: doEnableObjectSound stops a looping ambient sound and starts it
    /// again.
    #[test]
    fn scripts_toggle_object_ambient_sounds() {
        let mut catalog = crate::eva::tests::catalog();
        let ini = "
AudioSettings
  SampleCount2D = 16
End
AudioEvent Hum
  Sounds = tone
  Control = loop
  Type = ui global everyone
End
Object AmericaInfantryRanger
  SoundAmbient = Hum
End
";
        catalog
            .load_file(ini.as_bytes(), "Data/INI/Synthetic4.ini")
            .unwrap();
        let player = crate::playback::tests::playback();
        let mut triggers = Triggers::load(&catalog, &player.templates);
        let ids: Vec<u32> = player.world.core().objects().map(|o| o.actor.id).collect();
        let vfs = rgenerals_assets::vfs::VirtualFileSystem::empty();
        let mut audio = crate::audio::tests::toned(&vfs, crate::audio::Bank::load(&catalog));
        let listener = crate::audio::Listener {
            ground: [0.0; 3],
            camera: [0.0, 0.0, 300.0],
            local: Some(1),
            view: None,
        };
        audio.set_local(Some(1));
        let world = player.world.core();
        let mut frame = |audio: &mut Audio, notices: Vec<Notice>| {
            let pending = Pending {
                notices,
                ..Pending::default()
            };
            triggers.frame(audio, world, pending, Some(1));
            audio.update(world, &listener);
            audio.playing_2d().len()
        };
        assert_eq!(frame(&mut audio, vec![]), 3);
        let toggle = |enable| Notice::ObjectSound {
            object: ids[0],
            enable,
        };
        // A stopped loop finishes its playing clip.
        frame(&mut audio, vec![toggle(false)]);
        // Every clip ends; Drawable::update restarts the others' loops but not the
        // disabled one.
        crate::audio::tests::render(&audio, 200);
        let left: Vec<usize> = (0..4).map(|_| frame(&mut audio, vec![])).collect();
        assert_eq!(left, [0, 2, 2, 2]);
        assert_eq!(frame(&mut audio, vec![toggle(true)]), 3);
    }

    #[test]
    fn ambient_contain_and_damage_sounds() {
        let mut catalog = crate::eva::tests::catalog();
        let ini = "
AudioSettings
  SampleCount2D = 16
End
AudioEvent Hum
  Sounds = tone
  Control = loop
  Type = ui global everyone
End
AudioEvent Enter
  Sounds = tone
  Type = ui everyone
End
AudioEvent Load
  Sounds = tone
  Type = ui everyone
End
AudioEvent Hurt
  Sounds = tone
  Type = ui everyone
End
Object AmericaInfantryRanger
  SoundAmbient = Hum
  SoundEnter = Enter
  SoundOnDamaged = Hurt
  SoundOnReallyDamaged = NoSound
  Behavior = TransportContain ModuleTag_T
    EnterSound = Load
  End
End
";
        catalog
            .load_file(ini.as_bytes(), "Data/INI/Synthetic2.ini")
            .unwrap();
        let player = crate::playback::tests::playback();
        let mut triggers = Triggers::load(&catalog, &player.templates);
        let vfs = rgenerals_assets::vfs::VirtualFileSystem::empty();
        let mut audio = crate::audio::tests::toned(&vfs, crate::audio::Bank::load(&catalog));
        let listener = crate::audio::Listener {
            ground: [0.0; 3],
            camera: [0.0, 0.0, 300.0],
            local: Some(1),
            view: None,
        };
        audio.set_local(Some(1));
        let world = player.world.core();
        let mut frame = |audio: &mut Audio, notices: Vec<Notice>| {
            let pending = Pending {
                notices,
                ..Pending::default()
            };
            triggers.frame(audio, world, pending, Some(1));
            audio.update(world, &listener);
            let mut names: Vec<String> =
                audio.playing_2d().into_iter().map(str::to_owned).collect();
            names.sort();
            names
        };
        assert_eq!(frame(&mut audio, vec![]), ["Hum", "Hum", "Hum"]);
        let enter = |container, sounds| Notice::Contained {
            container,
            rider: 7,
            sounds,
        };
        let damaged = |state| Notice::DamageState { object: 7, state };
        let notices = vec![
            enter(91, true),
            enter(91, true),
            enter(42, false),
            damaged(BodyDamage::Damaged),
            damaged(BodyDamage::ReallyDamaged),
        ];
        assert_eq!(
            frame(&mut audio, notices),
            ["Enter", "Enter", "Hum", "Hum", "Hum", "Hurt", "Load"]
        );
    }

    /// Synthetic module data: preserve the pack/unpack gate, resolve named loops,
    /// stop them at the logic call, and clear their handles on restart.
    #[test]
    fn module_loops_resolve_stop_and_reset() {
        let mut catalog = crate::eva::tests::catalog();
        catalog
            .load_file(
                b"
AudioEvent Crash
  Sounds = tone
  Type = ui global everyone
  Control = loop
End
Object AmericaInfantryRanger
  Behavior = JetSlowDeathBehavior CrashTag
    DeathLoopSound = Crash
  End
  Behavior = BattlePlanUpdate PlanTag
    BombardmentPlanPackSoundName = Crash
    BombardmentPlanUnpackSoundName = NoSound
  End
End
",
                "Data/INI/SyntheticModule.ini",
            )
            .unwrap();
        let player = crate::playback::tests::playback();
        let world = player.world.core();
        let template = world.object(7).unwrap().template;
        let mut triggers = Triggers::load(&catalog, &player.templates);
        let gate = SoundSource::Module {
            module: "BattlePlanUpdate",
            field: "BombardmentPlanPackSoundName",
            require: "BombardmentPlanUnpackSoundName",
        };
        assert!(triggers.source(template, &gate).is_none());
        let vfs = rgenerals_assets::vfs::VirtualFileSystem::empty();
        let mut audio = crate::audio::tests::toned(&vfs, crate::audio::Bank::load(&catalog));
        let listener = crate::audio::Listener {
            ground: [0.0; 3],
            camera: [0.0, 0.0, 300.0],
            local: Some(1),
            view: None,
        };
        let notice = |on| Notice::Loop {
            object: 7,
            template,
            source: SoundSource::module("JetSlowDeathBehavior", "DeathLoopSound"),
            on,
        };
        triggers.notice(&mut audio, world, notice(true), Some(1));
        audio.update(world, &listener);
        assert_eq!(audio.playing_2d(), ["Crash"]);
        triggers.notice(&mut audio, world, notice(false), Some(1));
        crate::audio::tests::render(&audio, 250);
        audio.update(world, &listener);
        assert!(audio.playing_2d().is_empty());
        assert!(triggers.module_loops.is_empty());
        triggers.notice(&mut audio, world, notice(true), Some(1));
        assert_eq!(triggers.module_loops.len(), 1);
        triggers.reset();
        audio.reset();
        assert!(triggers.module_loops.is_empty());
    }

    /// Local integration of TunnelContain::onRemoving: a Rebel that entered one GLA
    /// tunnel and is evacuated from the other leaves with that tunnel's unload
    /// notice, so its GarrisonExit plays there and not at the network's primary.
    #[test]
    fn stock_tunnel_unload_sounds_at_the_exit_tunnel() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id, unit, x: f32, y: f32| {
            serde_json::json!({
                "id": id, "player": 1, "unit": unit, "position": [x, y, 40.0],
                "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
            })
        };
        let message =
            |tick, message| serde_json::json!({"tick": tick, "player": 1, "message": message});
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 400,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [
                object(1, "GLATunnelNetwork", 800.0, 1000.0),
                object(2, "GLATunnelNetwork", 1500.0, 1000.0),
                object(3, "GLAInfantryRebel", 800.0, 900.0),
            ],
            "messages": [
                message(5, serde_json::json!({"type": "create_selected_group", "new_group": true, "objects": [3]})),
                message(6, serde_json::json!({"type": "enter", "target": 1})),
                message(300, serde_json::json!({"type": "create_selected_group", "new_group": true, "objects": [2]})),
                message(301, serde_json::json!({"type": "evacuate"})),
            ],
            "construction": {"players": [{"player": 1, "money": 0}], "shroud_disabled": true}
        })).unwrap();
        let mut player = crate::playback::Playback::new(prepared, false);
        let mut removed = vec![];
        while player.world.tick() < 400 {
            player.single_step();
            removed.extend(
                player
                    .world
                    .core()
                    .notices()
                    .iter()
                    .filter_map(|n| match n {
                        Notice::Removed { container, rider } => Some((*container, *rider)),
                        _ => None,
                    }),
            );
        }
        assert_eq!(removed, [(2, 3)]);
    }

    /// Local integration: a Ranger captures an enemy power plant with the stock
    /// SpecialAbilityUpdate. Its button's cursors follow the target, the Ranger
    /// unpacks, raises the flag for the preparation time and packs with its task
    /// complete voice, and the plant flashes in the capturer's color with the defector
    /// tick while its owner is warned.
    #[test]
    fn stock_capture_conditions_sounds_and_flash() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id, player, unit, at: [f32; 2]| {
            serde_json::json!({
                "id": id, "player": player, "unit": unit, "position": [at[0], at[1], 40.0],
                "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
            })
        };
        let message =
            |tick, message| serde_json::json!({"tick": tick, "player": 1, "message": message});
        let power = "SpecialAbilityRangerCaptureBuilding";
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 3200,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [
                object(1, 1, "AmericaBarracks", [1000.0, 1000.0]),
                object(2, 1, "AmericaPowerPlant", [1000.0, 1300.0]),
                object(3, 1, "AmericaInfantryRanger", [1150.0, 1000.0]),
                object(4, 2, "AmericaPowerPlant", [1300.0, 1000.0]),
            ],
            "messages": [
                message(0, serde_json::json!({"type": "create_selected_group", "new_group": true, "objects": [1]})),
                message(1, serde_json::json!({"type": "queue_upgrade", "upgrade": "Upgrade_InfantryCaptureBuilding"})),
                message(1700, serde_json::json!({"type": "create_selected_group", "new_group": true, "objects": [3]})),
                message(1701, serde_json::json!({"type": "do_special_power_at_object", "power": power, "target": 4, "source": null})),
            ],
            "construction": {"players": [{"player": 1, "money": 5000}, {"player": 2, "money": 0}], "shroud_disabled": true}
        })).unwrap();
        let button = "Command_AmericaRangerCaptureBuilding";
        assert_eq!(
            prepared.control_bar.button_cursors.get(button),
            Some(&("CaptureBuilding".to_owned(), "GenericInvalid".to_owned()))
        );
        let mut player = crate::playback::Playback::new(prepared, false);
        let mut phases = vec![];
        let mut completions = vec![];
        let mut notices = vec![];
        let mut tinted = false;
        while player.world.tick() < 3200 {
            if player.world.tick() == 1701 {
                let mode = crate::input::Mode::Power {
                    button: button.into(),
                    power: power.into(),
                    source: 3,
                    at_object: true,
                    shortcut: false,
                };
                let at = |pick| crate::cursor::name(&player, &mode, Some(pick), false, false);
                assert_eq!(at(crate::input::Pick::Actor(4)), "CaptureBuilding");
                assert_eq!(
                    at(crate::input::Pick::Ground([1150.0, 1300.0, 40.0])),
                    "GenericInvalid"
                );
            }
            player.single_step();
            let core = player.world.core();
            let state = core.ability_conditions(3);
            let phase = state.map(|(c, _)| (c.unpacking, c.raising_flag, c.packing));
            if phases.last() != Some(&phase) {
                phases.push(phase);
            }
            if let Some((_, Some((_, frames)))) = state
                && completions.last() != Some(&frames)
            {
                completions.push(frames);
            }
            notices.extend(core.notices().iter().cloned());
            tinted |= crate::presentation::selection_tint(&player, 4) != [0.0; 3];
        }
        let unpacking = Some((true, false, false));
        let raising = Some((false, true, false));
        let packing = Some((false, false, true));
        // The approach sets nothing; preparation starts the frame unpacking ends.
        let approach = Some((false, false, false));
        assert_eq!(phases, [None, approach, unpacking, raising, packing, None]);
        // UnpackTime 3000, PreparationTime 20000 and PackTime 2000 ms.
        assert_eq!(completions.len(), 3, "{completions:?}");
        assert_eq!(completions[1], 600);
        let named = |n: &Notice| match n {
            Notice::Sound {
                object: 3,
                source: SoundSource::Named(s),
                ..
            } => Some(s.clone()),
            _ => None,
        };
        // The stock Ranger names no PackSound, UnpackSound, PrepSoundLoop or TriggerSound.
        assert_eq!(notices.iter().filter_map(named).count(), 0);
        assert!(
            !notices
                .iter()
                .any(|n| matches!(n, Notice::Loop { object: 3, .. }))
        );
        assert!(notices.iter().any(|n| matches!(
            n,
            Notice::Sound {
                object: 3,
                source: SoundSource::Field("VoiceTaskComplete"),
                ..
            }
        )));
        let flashes = notices
            .iter()
            .filter(|n| {
                matches!(
                    n,
                    Notice::CaptureFlash {
                        target: 4,
                        player: Some(1)
                    }
                )
            })
            .count();
        let ticks = notices
            .iter()
            .filter(|n| {
                matches!(
                    n,
                    Notice::Sound {
                        object: 4,
                        source: SoundSource::Misc("DefectorTimerTickSound"),
                        ..
                    }
                )
            })
            .count();
        assert!(
            flashes > 10 && flashes == ticks,
            "{flashes} flashes, {ticks} ticks"
        );
        assert!(tinted);
        for message in ["BuildingBeingStolen", "BuildingStolen"] {
            assert!(notices.contains(&Notice::Eva { player: 2, message }));
        }
        // defect(team, 1): a frame later the undetected defector's time ends in a
        // white flash and DefectorTimerDingSound.
        assert!(notices.contains(&Notice::CaptureFlash {
            target: 4,
            player: None
        }));
        assert!(notices.iter().any(|n| matches!(
            n,
            Notice::Sound {
                object: 4,
                source: SoundSource::Misc("DefectorTimerDingSound"),
                ..
            }
        )));
        // The capture's start pings the victim, and its defect again.
        for radar_data in [false, true] {
            assert!(notices.contains(&Notice::Infiltration {
                target: 4,
                player: 2,
                radar_data
            }));
        }
        assert_eq!(player.world.core().object(4).unwrap().actor.player, 1);
    }

    /// Stock data: the Crusader's voices and gun, Eva.ini's USA messages, MiscAudio
    /// and the Particle Cannon's timer resolve; the owner alone hears a selection voice
    /// and script music streams.
    #[test]
    fn stock_sounds_resolve_and_play() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let path = root.join("scenarios/skirmish-play-usa.json");
        let prepared = rgenerals_scenario::load_with_vfs(vfs, &path).unwrap();
        let catalog = Catalog::load(vfs).unwrap();
        let triggers = Triggers::load(&catalog, &prepared.templates);
        let crusader = prepared
            .templates
            .iter()
            .position(|t| t.name == "AmericaTankCrusader")
            .unwrap();
        let voice = |v| triggers.sound(crusader, v).map(str::to_owned);
        assert_eq!(
            voice(Voice::Field("VoiceSelect")).as_deref(),
            Some("CrusaderTankVoiceSelect")
        );
        assert_eq!(
            voice(Voice::PerUnit("VoiceCreate")).as_deref(),
            Some("CrusaderTankVoiceCreate")
        );
        assert_eq!(
            triggers.fire[crusader][0][0].sound.as_deref(),
            Some("CrusaderTankWeapon")
        );
        // Eva.ini: UnitLost rests 15 s and expires after 5 s; the USA side's sound.
        let eva = &triggers.eva;
        let lost = eva.info("UnitLost").unwrap();
        assert_eq!((lost.priority, lost.between, lost.expire), (1, 450, 150));
        let usa = lost.sides.iter().find(|(s, _)| s == "America").unwrap();
        assert_eq!(usa.1, ["EvaUSA_UnitLost"]);
        let attack = triggers.misc.get("RadarNotifyStructureUnderAttackSound");
        assert_eq!(
            attack.map(String::as_str),
            Some("RadarNotifyStructureUnderAttack")
        );
        assert_eq!(
            triggers.misc.get("CrateMoney").map(String::as_str),
            Some("CrateMoney")
        );
        // The unit sounds: move start, turret loop, ambient, task complete, enter and
        // fear; the Raptor's rubble ambient is NoSound.
        let field = |unit: &str, f: &str| {
            let t = prepared
                .templates
                .iter()
                .position(|t| t.name == unit)
                .unwrap();
            triggers
                .named(t, f)
                .map(|n| n.unwrap_or_else(|| "NoSound".into()))
        };
        for (unit, f, name) in [
            (
                "AmericaTankCrusader",
                "SoundMoveStart",
                "CrusaderTankMoveStart",
            ),
            ("AmericaJetRaptor", "SoundAmbient", "RaptorAmbientLoop"),
            ("AmericaJetRaptor", "SoundAmbientRubble", "NoSound"),
            (
                "AmericaVehicleDozer",
                "VoiceTaskComplete",
                "DozerUSAVoiceBuildComplete",
            ),
            ("AmericaVehicleHumvee", "SoundEnter", "HumveeEnter"),
            ("AmericaInfantryRanger", "VoiceFear", "RangerVoiceFear"),
        ] {
            assert_eq!(field(unit, f).as_deref(), Some(name), "{unit} {f}");
        }
        assert_eq!(
            voice(Voice::PerUnit("TurretMoveLoop")).as_deref(),
            Some("TurretMoveLoop")
        );
        assert!(triggers.misc.contains_key("AircraftWheelScreech"));
        let cannon = &triggers.powers["SuperweaponParticleUplinkCannon"];
        assert!(cannon.public_timer);
        assert_eq!(cannon.superweapon(), Some("PARTICLECANNON"));
        let bank = crate::audio::Bank::load(&catalog);
        for (unit, module, fields) in [
            (
                "AmericaStrategyCenter",
                "BattlePlanUpdate",
                &[
                    "BombardmentPlanUnpackSoundName",
                    "BombardmentPlanPackSoundName",
                    "BombardmentAnnouncementName",
                    "HoldTheLinePlanUnpackSoundName",
                    "HoldTheLinePlanPackSoundName",
                    "HoldTheLineAnnouncementName",
                    "SearchAndDestroyPlanUnpackSoundName",
                    "SearchAndDestroyPlanPackSoundName",
                    "SearchAndDestroyPlanIdleLoopSoundName",
                    "SearchAndDestroyAnnouncementName",
                ][..],
            ),
            (
                "AmericaParticleCannonUplink",
                "ParticleUplinkCannonUpdate",
                &[
                    "PoweringUpSoundLoop",
                    "UnpackToIdleSoundLoop",
                    "FiringToPackSoundLoop",
                    "GroundAnnihilationSoundLoop",
                ][..],
            ),
            (
                "AmericaVehicleComanche",
                "HelicopterSlowDeathBehavior",
                &["SoundDeathLoop"][..],
            ),
            (
                "AmericaParachute",
                "ParachuteContain",
                &["ParachuteOpenSound"][..],
            ),
            (
                "AmericaVehicleChinook",
                "SupplyTruckAIUpdate|ChinookAIUpdate|WorkerAIUpdate",
                &["SuppliesDepletedVoice"][..],
            ),
        ] {
            let t = prepared
                .templates
                .iter()
                .position(|t| t.name == unit)
                .unwrap();
            for field in fields {
                let source = SoundSource::module(module, field);
                let name = triggers
                    .source(t, &source)
                    .unwrap_or_else(|| panic!("{unit} {field}"));
                assert!(bank.info(name).is_some(), "{unit} {field}: {name}");
            }
        }
        // Stock Raptor leaves DeathLoopSound commented out; do not invent one.
        let raptor = prepared
            .templates
            .iter()
            .position(|t| t.name == "AmericaJetRaptor")
            .unwrap();
        assert!(
            triggers
                .source(
                    raptor,
                    &SoundSource::module("JetSlowDeathBehavior", "DeathLoopSound")
                )
                .is_none()
        );
        for name in [
            "EvaUSA_UnitLost",
            "RadarNotifyStructureUnderAttack",
            "GUICommandBarClick",
        ] {
            assert!(bank.info(name).is_some(), "{name}");
        }
        let gun = bank.info("CrusaderTankWeapon").unwrap();
        assert_eq!(gun.sounds, ["vcruweaa", "vcruweab", "vcruweac"]);
        assert_eq!((gun.limit, gun.volume), (2, 0.9));
        // DefaultSoundEffect's ranges carry over.
        assert_eq!((gun.min_range, gun.max_range), (175.0, 800.0));
        assert_eq!(bank.settings.samples_3d, 25);
        assert_eq!(bank.settings.fade_frames, 60);
        for name in [
            "SliderSFXVolume",
            "SliderVoiceVolume",
            "SliderMusicVolume",
            "ButtonAccept",
            "ButtonBack",
            "ButtonDefaults",
            "SFXVolumeLabel",
            "VoiceVolumeLabel",
            "MusicVolumeLabel",
        ] {
            assert!(
                prepared
                    .control_bar
                    .windows
                    .iter()
                    .any(|w| w.name == format!("OptionsMenu.wnd:{name}")),
                "{name}"
            );
        }
        let world = prepared.initial.core();
        let mut audio = Audio::new(vfs, bank, false);
        let listener = crate::audio::Listener {
            ground: [0.0; 3],
            camera: [0.0, -200.0, 300.0],
            local: Some(1),
            view: None,
        };
        audio.update(world, &listener);
        let mut select = Event::new("CrusaderTankVoiceSelect");
        select.player = Some(1);
        assert!(audio.add(&mut select, world) >= 6);
        audio.update(world, &listener);
        assert_eq!(audio.playing_2d(), ["CrusaderTankVoiceSelect"]);
        // An enemy's selection voice is not heard.
        let mut enemy = Event::new("CrusaderTankVoiceSelect");
        enemy.player = Some(2);
        assert_eq!(
            audio.add(&mut enemy, world),
            crate::audio::AHSV_NOT_FOR_LOCAL
        );
        // Script music streams the track from Data/Audio/Tracks.
        let mut track = Event::new("Game_USA_01");
        audio.add(&mut track, world);
        audio.update(world, &listener);
        assert_eq!(audio.music_track(), Some("Game_USA_01"));
        assert_eq!(audio.counts()[2], 1);
    }

    /// Local integration: pickAndPlayUnitVoiceResponse over the stock Ranger. Enter
    /// answers by target (VoiceEnter into its Humvee, VoiceGetHealed into its barracks,
    /// a HEAL_PAD, VoiceGarrison into its power plant, VoiceEnterHostile into an enemy
    /// bunker or tank); a mode switch takes
    /// the slot's mode voice; a capture takes the SpecialAbility module's
    /// InitiateSound; a force-attack on the ground without VoiceBombard says nothing;
    /// a move takes the first selected unit's VoiceMove.
    #[test]
    fn stock_ranger_voice_responses_follow_the_command() {
        use rgenerals_sim::objects::Message as M;
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id, player, unit, x| {
            serde_json::json!({
                "id": id, "player": player, "unit": unit, "position": [x, 1000.0, 40.0],
                "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
            })
        };
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 10,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [object(1, 1, "AmericaInfantryRanger", 1000.0),
                object(2, 1, "AmericaVehicleHumvee", 1050.0),
                object(3, 2, "ChinaTankBattleMaster", 1400.0),
                object(4, 2, "ChinaBunker", 1600.0),
                object(5, 1, "AmericaBarracks", 800.0),
                object(6, 1, "AmericaPowerPlant", 600.0)],
            "messages": [],
            "construction": {"players": [{"player": 1, "money": 0}, {"player": 2, "money": 0}],
                "shroud_disabled": true}
        }))
        .unwrap();
        let catalog = Catalog::load(vfs).unwrap();
        let triggers = Triggers::load(&catalog, &prepared.templates);
        let mut player = crate::playback::Playback::new(prepared, false);
        player.single_step();
        let world = player.world.core();
        let ranger = world.object(1).unwrap().template;
        let humvee = world.object(2).unwrap().template;
        let say = |objects: &[u32], message: M| triggers.response(world, objects, &message, false);
        let per_unit = |id, t, name| Some((id, t, Response::Voice(Voice::PerUnit(name))));
        assert_eq!(
            say(&[1], M::Enter { target: 2 }),
            per_unit(1, ranger, "VoiceEnter")
        );
        assert_eq!(
            say(&[1], M::Enter { target: 5 }),
            per_unit(1, ranger, "VoiceGetHealed")
        );
        assert_eq!(
            say(&[1], M::Enter { target: 6 }),
            per_unit(1, ranger, "VoiceGarrison")
        );
        for target in [3, 4] {
            assert_eq!(
                say(&[1], M::Enter { target }),
                per_unit(1, ranger, "VoiceEnterHostile")
            );
        }
        assert_eq!(
            say(&[1], M::SwitchWeapons { slot: 1 }),
            per_unit(1, ranger, "VoiceSecondaryWeaponMode")
        );
        assert_eq!(
            say(
                &[1],
                M::DoSpecialPowerAtObject {
                    power: "SpecialAbilityRangerCaptureBuilding".into(),
                    target: 4,
                    source: None,
                }
            ),
            Some((
                1,
                ranger,
                Response::Initiate(Some("RangerVoiceCapture".into()))
            ))
        );
        assert_eq!(
            say(&[1], M::DoForceAttackGround { position: [0.0; 3] }),
            None
        );
        assert_eq!(
            say(&[1], M::DoAttackObject { target: 3 }),
            Some((1, ranger, Response::Voice(Voice::Field("VoiceAttack"))))
        );
        assert_eq!(
            say(&[2, 1], M::DoMoveTo { position: [0.0; 3] }),
            Some((2, humvee, Response::Voice(Voice::Field("VoiceMove"))))
        );
        assert_eq!(
            say(
                &[1],
                M::DoWeapon {
                    slot: 1,
                    max_shots: 1
                }
            ),
            None
        );
    }

    /// Local integration: a Strategy Center's new plan shows its message label to
    /// every player (BattlePlanUpdate), and an exhausted overcharge tells its owner
    /// alone, with an information radar event (OverchargeBehavior).
    #[test]
    fn stock_plan_and_overcharge_messages_reach_their_players() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id, unit, x| {
            serde_json::json!({
                "id": id, "player": 1, "unit": unit, "position": [x, 1000.0, 40.0],
                "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
            })
        };
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 10,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [object(1, "AmericaStrategyCenter", 800.0),
                object(2, "ChinaPowerPlant", 1200.0)],
            "messages": [],
            "construction": {"players": [{"player": 1, "money": 0}, {"player": 2, "money": 0}],
                "shroud_disabled": true}
        }))
        .unwrap();
        let catalog = Catalog::load(vfs).unwrap();
        let player = crate::playback::Playback::new(prepared, false);
        let world = player.world.core();
        let notices = vec![
            Notice::BattlePlan { object: 1, plan: 2 },
            Notice::Information {
                object: 2,
                label: "GUI:OverchargeExhausted",
            },
        ];
        for local in [1, 2] {
            let mut triggers = Triggers::load(&catalog, &player.templates);
            let mut audio = crate::audio::tests::toned(vfs, crate::audio::Bank::load(&catalog));
            let pending = Pending {
                notices: notices.clone(),
                ..Default::default()
            };
            triggers.frame(&mut audio, world, pending, Some(local));
            let kinds: Vec<u8> = triggers.radar.events.iter().map(|e| e.kind).collect();
            if local == 1 {
                assert_eq!(
                    triggers.messages,
                    [
                        "MESSAGE:BattlePlanHoldTheLineInitiated",
                        "GUI:OverchargeExhausted"
                    ]
                );
                assert_eq!(kinds, [RADAR_BATTLE_PLAN, RADAR_INFORMATION]);
            } else {
                assert_eq!(
                    triggers.messages,
                    ["MESSAGE:BattlePlanHoldTheLineInitiated"]
                );
                assert_eq!(kinds, [RADAR_BATTLE_PLAN]);
            }
        }
    }
}
