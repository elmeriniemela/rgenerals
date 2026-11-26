//! Read-only combat indicators. No display placement enters World or its checksum.
use crate::playback::Playback;

#[derive(Debug, PartialEq, serde::Serialize)]
pub struct ActorView {
    pub id: u32,
    pub player: u32,
    pub health: f32,
    pub shots: u32,
    pub ammo: u32,
    pub phase: &'static str,
    pub shot_flash: bool,
    pub hit_flash: bool,
    pub position: Option<[f32; 3]>,
    pub within_range: Option<bool>,
}
/// Everything with a model draws; map objects without one (W3DTreeDraw trees draw
/// with the terrain's tree buffer) are not drawn as models.
pub fn presented(core: &rsage_sim::objects::World, actor: &rsage_sim::Actor) -> bool {
    actor.player < rsage_sim::objects::MAP_PLAYER_BASE
        || core
            .object(actor.id)
            .is_none_or(|o| core.templates()[o.template].draw.is_some())
}
/// What the local player sees of an object (`getShroudedStatus` at most PARTIAL_CLEAR):
/// their own always, others when a cell they touch is clear; a fogged structure draws its
/// ghost instead. `reveal` drops the fog (spectating).
pub fn visible(
    player: &Playback,
    view: &crate::terrain::View,
    o: &rsage_sim::objects::Object,
) -> bool {
    let core = player.world.core();
    let Some(local) = player.local else {
        return true;
    };
    if view.reveal || o.actor.player == local {
        return true;
    }
    // A disguised stealther shows as its disguise.
    if core.stealthed_undetected(o.actor.id) && core.disguised_as(o.actor.id).is_none() {
        return false;
    }
    if core.shroud().is_none() {
        return true;
    }
    if core.templates()[o.template].is_kind_of("ALWAYS_VISIBLE") {
        return true;
    }
    let status = if crate::ghost::ghosted(core, o) {
        view.ghosts.status(o.actor.id)
    } else {
        Some(crate::ghost::mobile_status(core, local, o.actor.id))
    };
    status.is_some_and(|s| s <= crate::ghost::Status::Partial)
}
/// Remaining supplies are public only while the live warehouse is visible.
/// A fog ghost retains geometry, not a live view into off-screen harvesting.
pub fn supply_cash(player: &Playback, view: &crate::terrain::View, id: u32) -> Option<u64> {
    let core = player.world.core();
    let object = core.object(id)?;
    if object.actor.health <= 0.0 || !visible(player, view, object) {
        return None;
    }
    core.warehouse_cash(id)
}
pub fn actors(player: &Playback) -> Vec<ActorView> {
    let states = player.world.attack_states();
    let queries = player.world.range_queries();
    let core = player.world.core();
    player
        .world
        .actors()
        .iter()
        .enumerate()
        .filter(|(_, a)| presented(core, a))
        .map(|(i, a)| {
            let recent = |source: bool| {
                player.recent.iter().any(|e| {
                    player.world.tick().saturating_sub(e.tick) <= 4
                        && if source {
                            e.source == a.id
                        } else {
                            e.target == a.id
                        }
                })
            };
            ActorView {
                position: player.world.positions().map(|p| p[i]),
                within_range: queries
                    .as_ref()
                    .and_then(|q| q.iter().find(|q| q.source == a.id).map(|q| q.within_range)),
                id: a.id,
                player: a.player,
                health: a.health,
                shots: a.shots,
                ammo: a.ammo,
                phase: if a.health == 0.0 {
                    "HEALTH ZERO"
                } else if let Some(s) = &states {
                    if s[i].firing {
                        "FIRE"
                    } else if s[i].aiming {
                        "AIM"
                    } else {
                        "IDLE"
                    }
                } else {
                    "WEAPON PROBE"
                },
                shot_flash: core
                    .object(a.id)
                    .and_then(|o| o.last_shot())
                    .is_some_and(|tick| Some(tick) == player.world.tick().checked_sub(1)),
                hit_flash: recent(false),
            }
        })
        .collect()
}
/// The local player's actor positions, else every presented actor's (camera focus).
pub fn positions(player: &Playback) -> Option<Vec<[f32; 3]>> {
    let actors = actors(player);
    let own = actors.iter().filter(|a| Some(a.player) == player.local);
    if own.clone().next().is_some() {
        return own.map(|a| a.position).collect();
    }
    actors.iter().map(|a| a.position).collect()
}
/// Object worlds tint the textured model by side (local player blue, others red)
/// and brighten the local selection; probes keep the plain texture.
pub fn tint(player: &Playback, actor: &ActorView) -> [f32; 3] {
    let core = player.world.core();
    let selected = player
        .local
        .is_some_and(|p| core.selection(p).contains(&actor.id));
    [if selected { 1.35 } else { 1.0 }; 3]
}
/// `TintEnvelope`: a color added to every light, attacking toward a peak, sustaining
/// and decaying back to rest.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TintEnvelope {
    current: [f32; 3],
    peak: [f32; 3],
    attack: [f32; 3],
    decay: [f32; 3],
    state: Envelope,
    sustain: u32,
    affect: bool,
}
#[derive(Debug, Clone, Copy, Default, PartialEq)]
enum Envelope {
    #[default]
    Rest,
    Attack,
    Sustain,
    Decay,
}
/// `SUSTAIN_INDEFINITELY`.
const SUSTAIN_INDEFINITELY: u32 = 0xffff_fffe;
const FADE_RATE_EPSILON: f32 = 0.001;
fn length(v: [f32; 3]) -> f32 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}
impl TintEnvelope {
    /// `play`: rates from the current color, then attack (or sustain when there).
    pub fn play(&mut self, peak: [f32; 3], attack: u32, decay: u32, sustain: u32) {
        self.peak = peak;
        let a = 1.0 / attack.max(1) as f32;
        self.attack = std::array::from_fn(|i| (peak[i] - self.current[i]) * a);
        let d = -1.0 / decay.max(1) as f32;
        self.decay = peak.map(|c| c * d);
        self.state = Envelope::Attack;
        self.sustain = sustain;
        self.affect = true;
        let delta: [f32; 3] = std::array::from_fn(|i| self.current[i] - peak[i]);
        if length(delta) <= FADE_RATE_EPSILON {
            self.state = Envelope::Sustain;
        }
    }
    /// `release`: head back to normal.
    pub fn release(&mut self) {
        self.state = Envelope::Decay;
    }
    pub fn update(&mut self) {
        match self.state {
            Envelope::Rest => {
                self.current = [0.0; 3];
                self.affect = false;
            }
            Envelope::Decay => {
                if length(self.decay) > length(self.current)
                    || length(self.current) <= FADE_RATE_EPSILON
                {
                    self.state = Envelope::Rest;
                    self.affect = false;
                } else {
                    self.current = std::array::from_fn(|i| self.current[i] + self.decay[i]);
                    self.affect = true;
                }
            }
            Envelope::Attack => {
                let delta: [f32; 3] = std::array::from_fn(|i| self.current[i] - self.peak[i]);
                if length(self.attack) > length(delta) || length(delta) <= FADE_RATE_EPSILON {
                    self.state = if self.sustain > 0 {
                        Envelope::Sustain
                    } else {
                        Envelope::Decay
                    };
                } else {
                    self.current = std::array::from_fn(|i| self.current[i] + self.attack[i]);
                    self.affect = true;
                }
            }
            Envelope::Sustain => {
                if self.sustain > 0 {
                    self.sustain -= 1;
                } else {
                    self.release();
                }
            }
        }
    }
    /// `getTintColor`: the color while effective.
    pub fn color(&self) -> Option<[f32; 3]> {
        self.affect.then_some(self.current)
    }
}
/// `DARK_GRAY_DISABLED_COLOR`.
const DISABLED_COLOR: [f32; 3] = [-0.5; 3];
/// Each drawable's `m_colorTintEnvelope` with its TINT_STATUS_DISABLED edge, stepped
/// once a logic frame (`Drawable::updateDrawable`; presentation only).
#[derive(Debug, Default)]
pub struct Tints(std::collections::HashMap<u32, (bool, TintEnvelope)>);
impl Tints {
    /// `Object::setDisabledUntil` sets TINT_STATUS_DISABLED for every disabled type but
    /// HELD, SCRIPT_DISABLED and UNMANNED, and `clearDisabled` clears it once none is
    /// left; the edge plays DARK_GRAY_DISABLED_COLOR over 30 frames or releases it.
    pub fn step(&mut self, core: &rsage_sim::objects::World) {
        let now = core.tick();
        self.0.retain(|id, _| core.object(*id).is_some());
        for o in core.objects() {
            let d = o.disabled_types(now);
            let disabled = d.underpowered || d.hacked || d.paralyzed || d.emp || d.subdued;
            let entry = self.0.entry(o.actor.id).or_default();
            if entry.0 != disabled {
                if disabled {
                    entry.1.play(DISABLED_COLOR, 30, 30, SUSTAIN_INDEFINITELY);
                } else {
                    entry.1.release();
                }
                entry.0 = disabled;
            }
            entry.1.update();
        }
    }
    pub fn color(&self, id: u32) -> [f32; 3] {
        self.0
            .get(&id)
            .and_then(|(_, e)| e.color())
            .unwrap_or([0.0; 3])
    }
    pub fn reset(&mut self) {
        self.0.clear();
    }
}
/// `Drawable::getSelectionColor` of a capture flash: TintEnvelope::play(color, 0, 4)
/// reaches the saturated house color on its first update, holds one more while
/// switching to decay, then loses a quarter per frame.
pub fn selection_tint(player: &Playback, id: u32) -> [f32; 3] {
    let Some(&(tick, capturer)) = player.flashes.get(&id) else {
        return [0.0; 3];
    };
    let scale = match player.world.tick().saturating_sub(tick) {
        0 | 1 => 1.0,
        2 => 0.75,
        3 => 0.5,
        4 => 0.25,
        _ => return [0.0; 3],
    };
    let house = house(player, capturer);
    if house == crate::ghost::NO_HOUSE {
        return [0.0; 3];
    }
    // Drawable::saturateRGB.
    let factor = player.control_bar.selection_flash_saturation;
    house.map(|c| (c * factor - factor * 0.5) * scale)
}
/// The owner's house color: the stock `ColorBlue` for the local player and `ColorRed`
/// for every other skirmish player; map players keep their materials.
pub fn house(player: &Playback, owner: u32) -> [f32; 3] {
    house_of(&player.control_bar, player.local, owner)
}
pub fn house_of(
    bar: &rsage_scenario::templates::ControlBar,
    local: Option<u32>,
    owner: u32,
) -> [f32; 3] {
    // A lobby slot's color (GameSlot::getColor); scenarios without a lobby keep the
    // local player blue and the others red.
    if let Some(c) = bar.house_colors.get(&owner) {
        return c.map(|v| v as f32 / 255.0);
    }
    let name = if Some(owner) == local {
        "ColorBlue"
    } else if owner < rsage_sim::objects::MAP_PLAYER_BASE {
        "ColorRed"
    } else {
        return crate::ghost::NO_HOUSE;
    };
    bar.multiplayer_colors
        .get(name)
        .map_or(crate::ghost::NO_HOUSE, |c| c.map(|v| v as f32 / 255.0))
}
pub fn color(actor: &ActorView, index: usize) -> [f32; 3] {
    if actor.health == 0.0 {
        [0.32, 0.34, 0.36]
    } else if actor.hit_flash {
        [1.0, 0.8, 0.25]
    } else if actor.shot_flash {
        [0.95, 0.95, 0.8]
    } else if index == 0 {
        [0.25, 0.65, 1.0]
    } else {
        [0.95, 0.3, 0.2]
    }
}

/// One line describing an original GameMessage, e.g. `T120 P1 MOVE TO 900 1300`.
pub fn message_text(r: &rsage_sim::objects::MessageRecord) -> String {
    use rsage_sim::objects::Message;
    let body = match &r.message {
        Message::CreateSelectedGroup { new_group, objects } => format!(
            "SELECT [{}]{}",
            objects
                .iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(" "),
            if *new_group { "" } else { " ADD" }
        ),
        Message::DestroySelectedGroup => "DESELECT".into(),
        Message::PurchaseScience { science } => format!("PURCHASE {science}"),
        Message::DoSpecialPower { power, .. } => format!("POWER {power}"),
        Message::DoSpecialPowerAtLocation {
            power, position, ..
        } => format!("POWER {power} AT {:.0} {:.0}", position[0], position[1]),
        Message::DoSpecialPowerAtObject { power, target, .. } => {
            format!("POWER {power} AT #{target}")
        }
        Message::DoSpecialPowerOverrideDestination {
            power, position, ..
        } => format!("RETARGET {power} AT {:.0} {:.0}", position[0], position[1]),
        Message::DoAttackObject { target } => format!("ATTACK OBJECT {target}"),
        Message::DoForceAttackObject { target } => format!("FORCE ATTACK OBJECT {target}"),
        Message::DoForceAttackGround { position } => {
            format!("FORCE FIRE AT {:.0} {:.0}", position[0], position[1])
        }
        Message::DoMoveTo { position } => format!("MOVE TO {:.0} {:.0}", position[0], position[1]),
        Message::AddWaypoint { position } => {
            format!("ADD WAYPOINT {:.0} {:.0}", position[0], position[1])
        }
        Message::CombatDrop { target, position } => match target {
            Some(id) => format!("COMBAT DROP AT #{id}"),
            None => format!("COMBAT DROP AT {:.0} {:.0}", position[0], position[1]),
        },
        Message::DoAttackMoveTo { position } => {
            format!("ATTACK MOVE TO {:.0} {:.0}", position[0], position[1])
        }
        Message::DoGuardPosition { position, .. } => {
            format!("GUARD {:.0} {:.0}", position[0], position[1])
        }
        Message::DoGuardObject { target, .. } => format!("GUARD #{target}"),
        Message::ResumeConstruction { target } => format!("RESUME #{target}"),
        Message::DozerCancelConstruct => "CANCEL CONSTRUCTION".into(),
        Message::DozerConstruct { unit, position, .. } => {
            format!("BUILD {unit} AT {:.0} {:.0}", position[0], position[1])
        }
        Message::DoStop => "STOP".into(),
        Message::DoScatter => "SCATTER".into(),
        Message::CreateFormation => "CREATE FORMATION".into(),
        Message::Sell => "SELL".into(),
        Message::QueueUpgrade { upgrade } => format!("QUEUE UPGRADE {upgrade}"),
        Message::CancelUpgrade { upgrade } => format!("CANCEL UPGRADE {upgrade}"),
        Message::DoRepair { target } => format!("REPAIR #{target}"),
        Message::Dock { target } => format!("DOCK {target}"),
        Message::GetRepaired { target } => format!("GET_REPAIRED {target}"),
        Message::GetHealed { target } => format!("GET_HEALED {target}"),
        Message::SwitchWeapons { slot } => format!("SWITCH_WEAPONS {slot}"),
        Message::Exit { object } => format!("EXIT {object}"),
        Message::DoWeaponAtLocation { slot, position, .. } => {
            format!("DO_WEAPON {slot} AT {:.0},{:.0}", position[0], position[1])
        }
        Message::DoWeaponAtObject { slot, target, .. } => format!("DO_WEAPON {slot} AT {target}"),
        Message::Enter { target } => format!("ENTER #{target}"),
        Message::Evacuate => "EVACUATE".into(),
        Message::InternetHack => "INTERNET HACK".into(),
        Message::EnableRetaliationMode { enabled } => format!("RETALIATION {enabled}"),
        Message::QueueUnitCreate {
            unit,
            production_id,
        } => format!("QUEUE {unit} #{production_id}"),
        Message::SetRallyPoint { object, position } => {
            format!("RALLY #{object} {:.0} {:.0}", position[0], position[1])
        }
        Message::CancelUnitCreate { production_id } => format!("CANCEL QUEUED #{production_id}"),
    };
    format!("T{} P{} {}", r.tick, r.player, body)
}

#[cfg(test)]
mod tint_tests {
    use super::*;
    /// Synthetic: TintEnvelope attacks over 30 frames, sustains, then decays back.
    #[test]
    fn tint_envelope_attacks_sustains_and_decays() {
        let mut e = TintEnvelope::default();
        e.play(DISABLED_COLOR, 30, 30, SUSTAIN_INDEFINITELY);
        // The attack ends once the rest is shorter than a step (float sums may stop
        // one step short), then sustains.
        for _ in 0..31 {
            e.update();
        }
        let peak = e.color().unwrap()[0];
        assert!((peak + 0.5).abs() <= 1.0 / 60.0 + 1e-4, "{peak}");
        for _ in 0..100 {
            e.update();
        }
        assert_eq!(e.color().unwrap()[0], peak);
        e.release();
        e.update();
        assert!((e.color().unwrap()[0] - peak - 1.0 / 60.0).abs() < 1e-4);
        for _ in 0..40 {
            e.update();
        }
        assert_eq!(e.color(), None);
    }
}
