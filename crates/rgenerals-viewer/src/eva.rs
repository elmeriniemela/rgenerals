//! EVA, the announcer (`Eva.cpp`; presentation only, docs/VIEWER.md#audio): callers
//! request a message for the frame (`setShouldPlay`), LowPower is checked from the local
//! player's power, and each requested message with Eva.ini data starts a check that
//! waits until it is the highest priority while no EVA speech plays, then plays one of
//! the local side's sounds; it is not requested again for TimeBetweenChecksMS, and an
//! unplayed check expires after ExpirationTimeMS.
use crate::audio::{Audio, Event};
use rgenerals_assets::data::{Catalog, Value};

/// `TheEvaMessageNames`, in EvaMessage order.
pub const MESSAGES: [&str; 54] = [
    "LOWPOWER",
    "INSUFFICIENTFUNDS",
    "SUPERWEAPONDETECTED_OWN_PARTICLECANNON",
    "SUPERWEAPONDETECTED_OWN_NUKE",
    "SUPERWEAPONDETECTED_OWN_SCUDSTORM",
    "SUPERWEAPONDETECTED_ALLY_PARTICLECANNON",
    "SUPERWEAPONDETECTED_ALLY_NUKE",
    "SUPERWEAPONDETECTED_ALLY_SCUDSTORM",
    "SUPERWEAPONDETECTED_ENEMY_PARTICLECANNON",
    "SUPERWEAPONDETECTED_ENEMY_NUKE",
    "SUPERWEAPONDETECTED_ENEMY_SCUDSTORM",
    "SUPERWEAPONLAUNCHED_OWN_PARTICLECANNON",
    "SUPERWEAPONLAUNCHED_OWN_NUKE",
    "SUPERWEAPONLAUNCHED_OWN_SCUDSTORM",
    "SUPERWEAPONLAUNCHED_ALLY_PARTICLECANNON",
    "SUPERWEAPONLAUNCHED_ALLY_NUKE",
    "SUPERWEAPONLAUNCHED_ALLY_SCUDSTORM",
    "SUPERWEAPONLAUNCHED_ENEMY_PARTICLECANNON",
    "SUPERWEAPONLAUNCHED_ENEMY_NUKE",
    "SUPERWEAPONLAUNCHED_ENEMY_SCUDSTORM",
    "SUPERWEAPONREADY_OWN_PARTICLECANNON",
    "SUPERWEAPONREADY_OWN_NUKE",
    "SUPERWEAPONREADY_OWN_SCUDSTORM",
    "SUPERWEAPONREADY_ALLY_PARTICLECANNON",
    "SUPERWEAPONREADY_ALLY_NUKE",
    "SUPERWEAPONREADY_ALLY_SCUDSTORM",
    "SUPERWEAPONREADY_ENEMY_PARTICLECANNON",
    "SUPERWEAPONREADY_ENEMY_NUKE",
    "SUPERWEAPONREADY_ENEMY_SCUDSTORM",
    "BUILDINGLOST",
    "BASEUNDERATTACK",
    "ALLYUNDERATTACK",
    "BEACONDETECTED",
    "ENEMYBLACKLOTUSDETECTED",
    "ENEMYJARMENKELLDETECTED",
    "ENEMYCOLONELBURTONDETECTED",
    "OWNBLACKLOTUSDETECTED",
    "OWNJARMENKELLDETECTED",
    "OWNCOLONELBURTONDETECTED",
    "UNITLOST",
    "GENERALLEVELUP",
    "VEHICLESTOLEN",
    "BUILDINGSTOLEN",
    "CASHSTOLEN",
    "UPGRADECOMPLETE",
    "BUILDINGBEINGSTOLEN",
    "BUILDINGSABOTAGED",
    "SUPERWEAPONLAUNCHED_OWN_GPS_SCRAMBLER",
    "SUPERWEAPONLAUNCHED_ALLY_GPS_SCRAMBLER",
    "SUPERWEAPONLAUNCHED_ENEMY_GPS_SCRAMBLER",
    "SUPERWEAPONLAUNCHED_OWN_SNEAK_ATTACK",
    "SUPERWEAPONLAUNCHED_ALLY_SNEAK_ATTACK",
    "SUPERWEAPONLAUNCHED_ENEMY_SNEAK_ATTACK",
    "EVA_INVALID",
];
const LOW_POWER: usize = 0;
const COUNT: usize = MESSAGES.len() - 1;

/// `nameToMessage` (case-insensitive).
pub fn message(name: &str) -> Option<usize> {
    MESSAGES[..COUNT]
        .iter()
        .position(|m| m.eq_ignore_ascii_case(name))
}

/// One `EvaCheckInfo`.
#[derive(Debug, Clone, PartialEq)]
pub struct Info {
    pub priority: u32,
    /// TimeBetweenChecksMS and ExpirationTimeMS, frames.
    pub between: u32,
    pub expire: u32,
    /// SideSounds: each side and its sounds.
    pub sides: Vec<(String, Vec<String>)>,
}
/// One `EvaCheck`.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Check {
    message: usize,
    triggered: u32,
    next: u32,
    played: bool,
}

pub struct Eva {
    infos: Vec<Option<Info>>,
    checks: Vec<Check>,
    should_play: [bool; COUNT],
    speech: Event,
    /// `m_enabled` (EVA_SET_ENABLED_DISABLED).
    enabled: bool,
}

impl Eva {
    /// `Eva::init`: Data\INI\Eva.ini; the first definition of a message wins.
    pub fn load(catalog: &Catalog) -> Eva {
        let mut infos = vec![None; COUNT];
        for block in catalog.of_kind("EvaEvent") {
            let Some(m) = message(block.name()) else {
                continue;
            };
            if infos[m].is_some() {
                continue;
            }
            let mut info = Info {
                priority: 1,
                between: 900,
                expire: 150,
                sides: vec![],
            };
            for e in &block.fields {
                match (e.token.as_str(), &e.value) {
                    ("Priority", Value::Int(p)) => info.priority = *p as u32,
                    ("Priority", Value::UInt(p)) => info.priority = *p,
                    // parseDurationUnsignedInt: the catalog holds frames.
                    ("TimeBetweenChecksMS", Value::UInt(f)) => info.between = *f,
                    ("ExpirationTimeMS", Value::UInt(f)) => info.expire = *f,
                    ("SideSounds", Value::Block { fields, .. }) => {
                        let side = crate::audio::last(fields, "Side")
                            .and_then(|v| match v {
                                Value::Str(s) => Some(s.clone()),
                                _ => crate::audio::tokens(v).into_iter().next(),
                            })
                            .unwrap_or_default();
                        let sounds = fields
                            .iter()
                            .filter(|f| f.token == "Sounds")
                            .flat_map(|f| crate::audio::tokens(&f.value))
                            .collect();
                        info.sides.push((side, sounds));
                    }
                    _ => {}
                }
            }
            infos[m] = Some(info);
        }
        Eva {
            infos,
            checks: vec![],
            should_play: [false; COUNT],
            enabled: true,
            speech: Event::new(""),
        }
    }
    /// The Eva.ini data of a message.
    #[cfg(test)]
    pub fn info(&self, name: &str) -> Option<&Info> {
        self.infos.get(message(name)?)?.as_ref()
    }
    /// `setShouldPlay`.
    pub fn set(&mut self, name: &str) {
        if let Some(m) = message(name) {
            self.should_play[m] = true;
        }
    }
    /// `Eva::reset`.
    pub fn reset(&mut self) {
        self.checks.clear();
        self.should_play = [false; COUNT];
        self.enabled = true;
    }
    /// `setEvaEnabled` on a change: the waiting messages are dropped.
    pub fn set_enabled(&mut self, enabled: bool) {
        if enabled != self.enabled {
            self.should_play = [false; COUNT];
            self.enabled = enabled;
        }
    }
    /// `Eva::update` for the logic frame: start the requested checks, then play the
    /// most important waiting one when no EVA speech is playing.
    pub fn update(
        &mut self,
        audio: &mut Audio,
        world: &rgenerals_sim::objects::World,
        local: Option<(u32, &str)>,
        low_power: bool,
    ) {
        let frame = world.tick();
        if !self.enabled || frame < 2 {
            return;
        }
        for m in 0..COUNT {
            // isTimeForCheck: no check of this message is waiting or resting.
            if self.checks.iter().any(|c| c.message == m) {
                continue;
            }
            // messageShouldPlay: shouldPlayLowPower, else shouldPlayGenericHandler.
            let play = local.is_some()
                && if m == LOW_POWER {
                    low_power
                } else {
                    std::mem::take(&mut self.should_play[m])
                };
            if play && let Some(info) = &self.infos[m] {
                self.checks.push(Check {
                    message: m,
                    triggered: frame,
                    next: frame + info.between,
                    played: false,
                });
            }
        }
        if let Some((player, side)) = local {
            self.process(audio, world, frame, player, side);
        }
        self.should_play = [false; COUNT];
    }
    /// `processPlayingMessages`.
    fn process(
        &mut self,
        audio: &mut Audio,
        world: &rgenerals_sim::objects::World,
        frame: u32,
        player: u32,
        side: &str,
    ) {
        let infos = &self.infos;
        self.checks.retain(|c| {
            let info = infos[c.message].as_ref().unwrap();
            let rested = c.next <= frame + 1 && c.played;
            let expired = c.triggered + info.expire <= frame && !c.played;
            !rested && !expired
        });
        if self.checks.is_empty() || audio.is_playing(self.speech.handle) {
            return;
        }
        let mut best: Option<usize> = None;
        let mut highest = 0;
        for (i, c) in self.checks.iter().enumerate() {
            let priority = infos[c.message].as_ref().unwrap().priority;
            if priority > highest && !c.played {
                best = Some(i);
                highest = priority;
            }
        }
        let Some(i) = best else {
            return;
        };
        let info = infos[self.checks[i].message].as_ref().unwrap();
        let mut name = String::new();
        if let Some((_, sounds)) = info
            .sides
            .iter()
            .find(|(s, _)| s.eq_ignore_ascii_case(side))
            && !sounds.is_empty()
        {
            name = sounds[audio.random_int(0, sounds.len() as i32 - 1) as usize].clone();
        }
        let check = &mut self.checks[i];
        check.played = true;
        check.next = frame + info.between;
        self.speech.name = name;
        self.speech.player = Some(player);
        self.speech.handle = audio.add(&mut self.speech, world);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::audio::tests::{render, toned};

    /// Synthetic Eva.ini and sounds over the synthetic Ranger world.
    pub(crate) const INI: &str = "
AudioEvent DefaultSoundEffect
  Volume = 100
End
AudioEvent BLost
  Sounds = tone
  Type = ui player
End
AudioEvent ULost
  Sounds = tone
  Type = ui player
End
AudioEvent Power
  Sounds = tone
  Type = ui player
End
EvaEvent BuildingLost
  Priority = 7
  TimeBetweenChecksMS = 1000
  ExpirationTimeMS = 100
  SideSounds
    Side = China
    Sounds = Nothing
  End
  SideSounds
    Side = America
    Sounds = BLost
  End
End
EvaEvent UnitLost
  Priority = 5
  ExpirationTimeMS = 100
  SideSounds
    Side = America
    Sounds = ULost
  End
End
EvaEvent LowPower
  Priority = 2
  TimeBetweenChecksMS = 120000
  SideSounds
    Side = America
    Sounds = Power
  End
End
";
    pub(crate) fn catalog() -> Catalog {
        let mut catalog = Catalog::empty();
        catalog
            .load_file(INI.as_bytes(), "Data/INI/Synthetic.ini")
            .unwrap();
        catalog
    }

    /// Synthetic, source-derived: Eva::update and processPlayingMessages. Durations
    /// round up to frames; two requests in a frame play the higher priority with the
    /// local side's sound; the other waits while the speech plays and expires after
    /// ExpirationTimeMS; a played message rests for TimeBetweenChecksMS; LowPower is
    /// checked from the player's power, not requested.
    #[test]
    fn eva_plays_the_most_important_message_then_rests() {
        let catalog = catalog();
        let mut eva = Eva::load(&catalog);
        let info = eva.info("BuildingLost").unwrap().clone();
        assert_eq!((info.priority, info.between, info.expire), (7, 30, 3));
        let vfs = rgenerals_assets::vfs::VirtualFileSystem::empty();
        let mut audio = toned(&vfs, crate::audio::Bank::load(&catalog));
        let mut player = crate::playback::tests::playback();
        let listener = crate::audio::Listener {
            ground: [0.0; 3],
            camera: [0.0, 0.0, 300.0],
            local: Some(1),
            view: None,
        };
        let local = Some((1, "America"));
        let step = |player: &mut crate::playback::Playback, audio: &mut Audio, eva: &mut Eva| {
            player.single_step();
            eva.update(audio, player.world.core(), local, false);
            audio.update(player.world.core(), &listener);
        };
        for _ in 0..2 {
            step(&mut player, &mut audio, &mut eva);
        }
        eva.set("UnitLost");
        eva.set("BuildingLost");
        step(&mut player, &mut audio, &mut eva);
        assert_eq!(audio.playing_2d(), ["BLost"]);
        // UnitLost waits behind the playing speech until it expires.
        for _ in 0..4 {
            step(&mut player, &mut audio, &mut eva);
        }
        render(&audio, 200);
        step(&mut player, &mut audio, &mut eva);
        assert!(audio.playing_2d().is_empty(), "{:?}", audio.playing_2d());
        // Within TimeBetweenChecksMS a new BuildingLost request is ignored.
        eva.set("BuildingLost");
        step(&mut player, &mut audio, &mut eva);
        assert!(audio.playing_2d().is_empty());
        for _ in 0..30 {
            step(&mut player, &mut audio, &mut eva);
        }
        eva.set("BuildingLost");
        step(&mut player, &mut audio, &mut eva);
        assert_eq!(audio.playing_2d(), ["BLost"]);
        // Once the speech has ended, low power is announced unrequested.
        render(&audio, 200);
        audio.update(player.world.core(), &listener);
        player.single_step();
        eva.update(&mut audio, player.world.core(), local, true);
        audio.update(player.world.core(), &listener);
        assert_eq!(audio.playing_2d(), ["Power"]);
    }
}
