//! Multiplayer beacons on the client: `BeaconClientUpdate` (the house-color
//! BeaconSmoke system and radar pulses), `hideBeacon`, and the placement feedback
//! GameLogicDispatch gives the local player for MSG_PLACE_BEACON and
//! MSG_REMOVE_BEACON.
use rgenerals_assets::data::Value;
use rgenerals_sim::objects::{Notice, World};
use rgenerals_sim::players::Relationship;
use std::collections::{BTreeMap, BTreeSet};

/// The client update module this file ports.
pub const UPDATE: &str = "BeaconClientUpdate";

/// BeaconClientUpdateModuleData: RadarPulseFrequency and RadarPulseDuration (frames).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spec {
    pub between: u32,
    pub duration: u32,
}
impl Spec {
    pub fn parse(fields: &[rgenerals_assets::data::Entry]) -> Self {
        let frames = |token: &str, default: u32| {
            fields
                .iter()
                .rfind(|e| e.token == token)
                .and_then(|e| match e.value {
                    Value::UInt(v) => Some(v),
                    Value::Int(v) => u32::try_from(v).ok(),
                    Value::Real(v) => Some(v as u32),
                    _ => None,
                })
                .unwrap_or(default)
        };
        Spec {
            between: frames("RadarPulseFrequency", 30),
            duration: frames("RadarPulseDuration", 15),
        }
    }
}

/// A key as EditBeaconText sees it (GadgetTextEntryInput, BeaconWindowInput).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EntryKey<'a> {
    Escape,
    Enter,
    Backspace,
    Text(&'a str),
    /// The arrow and Tab keys (focus moves; nothing else takes them).
    Navigation,
    /// Ctrl/Alt combinations, Delete, the function and paging keys: the game's.
    Passed,
}
/// What a key in EditBeaconText asks of the game.
#[derive(Debug, Clone, PartialEq)]
pub enum EntryAction {
    /// BeaconWindowInput's Escape: deselect everything.
    Deselect,
    /// GEM_EDIT_DONE with one object selected: MSG_SET_BEACON_TEXT.
    Send(String),
    Nothing,
}

/// One beacon drawable's client state.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Beacon {
    /// `m_particleSystemID` (None until created; 0 when no template was found).
    pub smoke: Option<u32>,
    /// `m_lastRadarPulse`.
    pub last_pulse: u32,
}

#[derive(Debug, Clone, Default)]
pub struct Beacons {
    /// Per template index: its BeaconClientUpdate.
    pub specs: Vec<Option<Spec>>,
    pub live: BTreeMap<u32, Beacon>,
    /// `hideBeacon`'s drawables (hidden, without shadows, smoke stopped).
    pub hidden: BTreeSet<u32>,
    /// The radar pulses this frame: position and frames to live.
    pub pulses: Vec<([f32; 3], u32)>,
    /// EditBeaconText of the selected own beacon (`populateBeacon`): the beacon and
    /// the text being typed.
    pub entry: Option<(u32, String)>,
}

/// Whether `local` sees `placer`'s beacon: `placer` counts it an ally (a player is
/// its own), or `local` observes.
pub fn shown_to(core: &World, local: Option<u32>, placer: u32) -> bool {
    let Some(local) = local else { return true };
    let observer = core
        .players()
        .and_then(|r| r.player(local))
        .is_some_and(|p| p.faction == "FactionObserver");
    observer || core.player_relationship(placer, local) == Relationship::Allies
}

/// `BeaconSmoke%6.6X` of an indicator color.
pub fn smoke_name([r, g, b]: [u8; 3]) -> String {
    format!("BeaconSmoke{r:02X}{g:02X}{b:02X}")
}

impl Beacons {
    /// Each world template's BeaconClientUpdate, by template index.
    pub fn load_specs(
        &mut self,
        templates: &[rgenerals_sim::objects::ThingTemplate],
        things: &rgenerals_assets::data::Things,
    ) {
        self.specs = (templates.iter())
            .map(|t| {
                let thing = things.get(&t.name)?;
                let m = (thing.client_updates.iter()).find(|m| m.module.name == UPDATE)?;
                Some(Spec::parse(&m.module.fields))
            })
            .collect();
    }
    /// `populateBeacon` on a context switch: the selected beacon (`selected`), when
    /// locally controlled, gets EditBeaconText with its caption and the keyboard
    /// focus; any other context drops the entry.
    pub fn follow(&mut self, core: &World, selected: Option<u32>, local: Option<u32>) {
        let own = selected.filter(|&id| {
            core.object(id)
                .is_some_and(|o| Some(o.actor.player) == local)
        });
        match own {
            Some(id) if self.entry.as_ref().is_some_and(|(e, _)| *e == id) => {}
            Some(id) => self.entry = Some((id, core.caption(id).unwrap_or_default().to_owned())),
            None => self.entry = None,
        }
    }
    /// The logic frame's beacon notices: a beacon `local` must not see is hidden at
    /// once, and so is one `local` removed from its view.
    pub fn notices(&mut self, core: &World, local: Option<u32>) {
        for notice in core.notices() {
            match *notice {
                Notice::BeaconPlaced { player, object } if !shown_to(core, local, player) => {
                    self.hidden.insert(object);
                }
                Notice::BeaconHidden { player, object } if Some(player) == local => {
                    self.hidden.insert(object);
                }
                _ => {}
            }
        }
    }
    /// `BeaconClientUpdate::clientUpdate` for every beacon drawable: its smoke is
    /// created once (`create(object, owner)` gives the system), and a shown beacon pulses on
    /// the radar once RadarPulseFrequency frames have passed since the last pulse.
    pub fn step(&mut self, core: &World, mut create: impl FnMut(u32, u32) -> Option<u32>) {
        let now = core.tick();
        self.pulses.clear();
        let mut alive = BTreeSet::new();
        for o in core.objects() {
            let Some(Some(spec)) = self.specs.get(o.template) else {
                continue;
            };
            let id = o.actor.id;
            alive.insert(id);
            let beacon = self.live.entry(id).or_insert(Beacon {
                smoke: None,
                last_pulse: now,
            });
            if beacon.smoke.is_none() {
                beacon.smoke = Some(create(id, o.actor.player).unwrap_or(0));
            }
            if !self.hidden.contains(&id) && now > beacon.last_pulse + spec.between {
                self.pulses.push((o.position, spec.duration));
                beacon.last_pulse = now;
            }
        }
        self.live.retain(|id, _| alive.contains(id));
        self.hidden.retain(|id| alive.contains(id));
    }
    /// A key while EditBeaconText has the focus; `None` passes it to the game. `lone`
    /// is a selection of one object; `max` the entry's MAXLEN.
    pub fn entry_key(&mut self, key: EntryKey, lone: bool, max: usize) -> Option<EntryAction> {
        let (_, text) = self.entry.as_mut()?;
        Some(match key {
            EntryKey::Passed => return None,
            EntryKey::Escape => EntryAction::Deselect,
            EntryKey::Enter if lone => EntryAction::Send(text.clone()),
            EntryKey::Enter | EntryKey::Navigation => EntryAction::Nothing,
            EntryKey::Backspace => {
                crate::netui::edit(text, true, None, max);
                EntryAction::Nothing
            }
            EntryKey::Text(typed) => {
                crate::netui::edit(text, false, Some(typed), max);
                EntryAction::Nothing
            }
        })
    }
    /// The smoke systems `hideBeacon` stops.
    pub fn stopped(&self) -> impl Iterator<Item = u32> + '_ {
        self.hidden
            .iter()
            .filter_map(|id| self.live.get(id)?.smoke.filter(|&s| s != 0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Source-derived BeaconClientUpdate: the smoke template names the house color in
    /// six hex digits, and the module data defaults to a pulse every 30 frames lasting
    /// 15.
    #[test]
    fn beacon_smoke_and_pulse_defaults() {
        assert_eq!(smoke_name([0xff, 0x80, 0x0a]), "BeaconSmokeFF800A");
        assert_eq!(
            Spec::parse(&[]),
            Spec {
                between: 30,
                duration: 15
            }
        );
    }
}
