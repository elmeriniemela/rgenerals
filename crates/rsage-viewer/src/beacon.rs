//! Multiplayer beacons on the client: `BeaconClientUpdate` (the house-color
//! BeaconSmoke system and radar pulses), `hideBeacon`, and the placement feedback
//! GameLogicDispatch gives the local player for MSG_PLACE_BEACON and
//! MSG_REMOVE_BEACON.
use rsage_assets::data::Value;
use rsage_sim::objects::{Notice, World};
use rsage_sim::players::Relationship;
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
    pub fn parse(fields: &[rsage_assets::data::Entry]) -> Self {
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

/// One beacon drawable's client state.
#[derive(Debug, Clone, Default, PartialEq)]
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
