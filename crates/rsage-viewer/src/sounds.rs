//! Where sounds start (presentation only, docs/VIEWER.md#audio): the original
//! `addAudioEvent` call sites the viewer observes through each logic frame's outputs
//! and the local player's accepted commands, played through `audio::Audio`.
use crate::audio::{Audio, Event, last, sound};
use crate::particles::FxSound;
use rsage_assets::data::{Catalog, Things, Value};
use std::collections::HashMap;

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
    pub produced: Vec<rsage_sim::objects::Produced>,
    pub fx: Vec<FxSound>,
}
impl Pending {
    /// Record one finished logic frame.
    pub fn frame(&mut self, core: &rsage_sim::objects::World) {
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
        self.produced.extend_from_slice(core.produced());
    }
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
    per_unit: Vec<HashMap<String, String>>,
    /// Per template index, weapon set and slot.
    fire: Vec<Vec<[Fire; 3]>>,
    events: HashMap<(usize, Voice), Event>,
    /// FiringTracker: per object, the looping fire sound's handle and stop frame.
    looping: HashMap<u32, (u32, u32)>,
}
impl Triggers {
    pub fn load(catalog: &Catalog, templates: &[rsage_sim::objects::ThingTemplate]) -> Self {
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
        let mut per_unit = vec![];
        let mut fire = vec![];
        for t in templates {
            let thing = things.as_ref().and_then(|th| th.get(&t.name));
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
        Triggers {
            fields,
            per_unit,
            fire,
            events: HashMap::new(),
            looping: HashMap::new(),
        }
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
        world: &rsage_sim::objects::World,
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
    /// One logic frame's sounds, in the original's order within the frame.
    pub fn frame(&mut self, audio: &mut Audio, world: &rsage_sim::objects::World, p: Pending) {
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
        for made in p.produced {
            let Some(o) = world.object(made.object) else {
                continue;
            };
            // ProductionUpdate::update: VoiceCreated, then the first object's
            // UnitSpecificSounds VoiceCreate.
            let template = o.template;
            self.play(
                audio,
                world,
                template,
                Voice::Field("VoiceCreated"),
                made.object,
            );
            if made.first {
                let v = Voice::PerUnit("VoiceCreate");
                self.play(audio, world, template, v, made.object);
            }
        }
        // SoundFXNugget::doFXPos/doFXObj.
        for fx in p.fx {
            let mut event = Event::at(&fx.name, fx.at);
            event.player = fx.player;
            audio.add(&mut event, world);
        }
    }
    /// `FiringTracker::shotFired`.
    fn shot_fired(&mut self, audio: &mut Audio, world: &rsage_sim::objects::World, s: &Shot) {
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
    /// `pickAndPlayUnitVoiceResponse` for the first of the selected objects that has
    /// the voice.
    pub fn voice(
        &mut self,
        audio: &mut Audio,
        world: &rsage_sim::objects::World,
        objects: &[u32],
        voice: Voice,
    ) {
        for &id in objects {
            let Some(o) = world.object(id) else {
                continue;
            };
            if world.templates()[o.template].is_kind_of("IGNORED_IN_GUI") {
                continue;
            }
            self.play(audio, world, o.template, voice, id);
            return;
        }
    }
    pub fn reset(&mut self) {
        self.looping.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Stock data: the Crusader's voices, gun and death resolve to stock WAV files that
    /// decode, and the voice of a non-random event plays its sounds in turn.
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
        let bank = crate::audio::Bank::load(&catalog);
        let gun = bank.info("CrusaderTankWeapon").unwrap();
        assert_eq!(gun.sounds, ["vcruweaa", "vcruweab", "vcruweac"]);
        assert_eq!((gun.limit, gun.volume), (2, 0.9));
        // DefaultSoundEffect's ranges carry over.
        assert_eq!((gun.min_range, gun.max_range), (175.0, 800.0));
        assert_eq!(bank.settings.samples_3d, 25);
        assert_eq!(bank.settings.fade_frames, 60);
        let world = prepared.initial.core();
        let mut audio = Audio::new(vfs, bank, false);
        let listener = crate::audio::Listener {
            ground: [0.0; 3],
            camera: [0.0, -200.0, 300.0],
            local: Some(1),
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
}
