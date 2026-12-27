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
pub fn presented(core: &rgenerals_sim::objects::World, actor: &rgenerals_sim::Actor) -> bool {
    actor.player < rgenerals_sim::objects::MAP_PLAYER_BASE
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
    o: &rgenerals_sim::objects::Object,
) -> bool {
    let core = player.world.core();
    let Some(local) = player.local else {
        return true;
    };
    if view.reveal {
        return true;
    }
    // W3DScienceModelDraw hides itself from an active player without the science
    // (the GLA's salvage crates); observers see it.
    if let Some(science) =
        (player.templates[o.template].draw.as_ref()).and_then(|d| d.required_science.as_deref())
        && !core.has_science(local, science)
        && !core.player_defeated(local)
    {
        return false;
    }
    if o.actor.player == local {
        return true;
    }
    // STEALTHLOOK_INVISIBLE hides it; a disguised stealther shows as its disguise.
    if stealth_look(core, Some(local), o) == StealthLook::Invisible {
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
/// `TintEnvelope`: a color added to every light, attacking toward a peak, sustaining
/// and decaying back to rest.
#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TintEnvelope {
    current: [f32; 3],
    peak: [f32; 3],
    attack: [f32; 3],
    decay: [f32; 3],
    state: Envelope,
    sustain: u32,
    affect: bool,
}
#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize)]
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
/// EMPUpdate's `saturateRGB`.
fn saturate(color: [f32; 3], factor: f32) -> [f32; 3] {
    color.map(|c| c * factor - factor * 0.5)
}
/// `Drawable::getInstanceScale`: the template's `Scale`, or `EMPUpdate::update`'s
/// scale after the pulse's updates so far (StartScale eased 5% a frame toward the
/// target scale).
pub fn instance_scale(core: &rgenerals_sim::objects::World, id: u32) -> f32 {
    let Some(pulse) = core.emp_pulse(id) else {
        return core.object(id).map_or(1.0, |o| {
            let t = &core.templates()[o.template];
            t.draw.as_ref().map_or(1.0, |d| d.asset_scale)
        });
    };
    let updates = core.tick().saturating_sub(pulse.start).min(i32::MAX as u32) as i32;
    let target = pulse.target_scale;
    target - (target - pulse.data.start_scale) * 0.95f32.powi(updates)
}
/// `DARK_GRAY_DISABLED_COLOR`.
const DISABLED_COLOR: [f32; 3] = [-0.5; 3];
/// `SUBDUAL_DAMAGE_COLOR`.
const SUBDUAL_COLOR: [f32; 3] = [-0.2, -0.2, 0.8];
/// `FRENZY_COLOR` and `FRENZY_COLOR_INFANTRY`.
const FRENZY_COLOR: [f32; 3] = [0.2, -0.2, -0.2];
const FRENZY_COLOR_INFANTRY: [f32; 3] = [0.0, -0.7, -0.7];
/// Each drawable's `m_colorTintEnvelope` with its TINT_STATUS_DISABLED edge, stepped
/// once a logic frame (`Drawable::updateDrawable`; presentation only).
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Tints(
    /// Each drawable's `m_prevTintStatus` (disabled, gaining subdual damage,
    /// frenzied) and envelope.
    std::collections::HashMap<u32, ((bool, bool, bool), TintEnvelope)>,
    /// Each drawable's `m_flashCount` and `m_flashColor` (scripted flashes).
    std::collections::HashMap<u32, (i32, [f32; 3])>,
    /// The script flash requests already taken.
    usize,
);
impl Tints {
    /// `Object::setDisabledUntil` sets TINT_STATUS_DISABLED for every disabled type but
    /// HELD, SCRIPT_DISABLED and UNMANNED, and `clearDisabled` clears it once none is
    /// left; TempWeaponBonusHelper sets TINT_STATUS_FRENZY while a temporary bonus
    /// runs, and notifySubdualDamage TINT_STATUS_GAINING_SUBDUAL_DAMAGE from a hit to
    /// the next heal step. A status edge plays DARK_GRAY_DISABLED_COLOR over 30 frames,
    /// else SUBDUAL_DAMAGE_COLOR over 150, else FRENZY_COLOR (FRENZY_COLOR_INFANTRY
    /// for infantry) over 30, or releases the tint.
    /// NAMED/TEAM_FLASH set a drawable's flash count and color (white, or the object's
    /// indicator color); every DRAWABLE_FRAMES_PER_FLASH frames a counted flash plays
    /// `colorFlash` (no attack, four decay frames) on the same envelope.
    pub fn step(
        &mut self,
        core: &rgenerals_sim::objects::World,
        indicator: impl Fn(u32) -> [f32; 3],
    ) {
        let now = core.tick();
        self.0.retain(|id, _| core.object(*id).is_some());
        self.1.retain(|id, _| core.object(*id).is_some());
        if let Some(engine) = core.script_engine() {
            for &(_, id, count, color) in engine.flashes.iter().skip(self.2) {
                let color = match color {
                    Some(c) => [16, 8, 0].map(|s| ((c >> s) & 0xff) as f32 / 255.0),
                    None => indicator(id),
                };
                self.1.insert(id, (count, color));
            }
            self.2 = engine.flashes.len();
        }
        for o in core.objects() {
            let d = o.disabled_types(now);
            let disabled = d.underpowered
                || d.script_underpowered
                || d.hacked
                || d.paralyzed
                || d.emp
                || d.subdued
                || core.emp_downed(o.actor.id);
            let frenzy = core.frenzied(o.actor.id);
            let subdual = core.gaining_subdual(o.actor.id);
            let entry = self.0.entry(o.actor.id).or_default();
            if let Some((count, color)) = self.1.get_mut(&o.actor.id)
                && *count > 0
                && now.is_multiple_of(15)
            {
                entry.1.play(*color, 0, 4, 0);
                *count -= 1;
            }
            // EMPUpdate::update (logic, before updateDrawable): the saturated
            // StartColor held until StartFadeTime, then a flash attacking toward the
            // saturated EndColor over the rest of its life.
            if let Some(pulse) = core.emp_pulse(o.actor.id) {
                let frame = now.saturating_sub(1);
                let fade = pulse.start + pulse.data.fade;
                if frame < fade {
                    entry.1.play(saturate(pulse.data.start_color, 2.0), 0, 0, 1);
                } else if frame == fade {
                    let attack = pulse.data.life.saturating_sub(pulse.data.fade);
                    entry
                        .1
                        .play(saturate(pulse.data.end_color, 5.0), attack, 9999, 1);
                }
            }
            if entry.0 != (disabled, subdual, frenzy) {
                if disabled {
                    entry.1.play(DISABLED_COLOR, 30, 30, SUSTAIN_INDEFINITELY);
                } else if subdual {
                    entry.1.play(SUBDUAL_COLOR, 150, 150, SUSTAIN_INDEFINITELY);
                } else if frenzy {
                    let infantry = core.templates()[o.template].is_kind_of("INFANTRY");
                    let color = if infantry {
                        FRENZY_COLOR_INFANTRY
                    } else {
                        FRENZY_COLOR
                    };
                    entry.1.play(color, 30, 30, SUSTAIN_INDEFINITELY);
                } else {
                    entry.1.release();
                }
                entry.0 = (disabled, subdual, frenzy);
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
        *self = Self::default();
    }
    /// A loaded game's earlier flash requests stay taken.
    pub fn skip_flashes(&mut self, core: &rgenerals_sim::objects::World) {
        self.2 = core.script_engine().map_or(0, |e| e.flashes.len());
    }
}
/// `Object::getIndicatorColor`: a script's custom color, else the house color of the
/// owner as the local player sees it (GarrisonContain's `setIndicatorColor` with
/// `getApparentControllingPlayer`).
pub fn indicator_color(
    core: &rgenerals_sim::objects::World,
    bar: &rgenerals_scenario::templates::ControlBar,
    local: Option<u32>,
    o: &rgenerals_sim::objects::Object,
) -> [f32; 3] {
    match o.custom_color {
        Some(c) => [16, 8, 0].map(|s| ((c >> s) & 0xff) as f32 / 255.0),
        None => {
            let owner = core
                .apparent_owner(o.actor.id, local)
                .unwrap_or(o.actor.player);
            house_of(bar, local, owner)
        }
    }
}
/// `StealthLookType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum StealthLook {
    None,
    VisibleFriendly,
    DisguisedEnemy,
    VisibleDetected,
    VisibleFriendlyDetected,
    Invisible,
}
/// `StealthUpdate::calcStealthedStatusForPlayer` for the local player (an observer or
/// a defeated player is everyone's ally).
pub fn stealth_look(
    core: &rgenerals_sim::objects::World,
    local: Option<u32>,
    o: &rgenerals_sim::objects::Object,
) -> StealthLook {
    let id = o.actor.id;
    if o.actor.health <= 0.0 || !core.stealthed(id) {
        return StealthLook::None;
    }
    let allied = local.is_none_or(|l| {
        core.player_defeated(l)
            || core.player_relationship(o.actor.player, l)
                == rgenerals_sim::players::Relationship::Allies
    });
    let disguises = o.modules.iter().any(|m| {
        matches!(
            m,
            ModuleData::Stealth {
                disguises: true,
                ..
            }
        )
    });
    if disguises {
        return if !allied && core.disguised_as(id).is_some() {
            StealthLook::DisguisedEnemy
        } else {
            StealthLook::None
        };
    }
    match (core.stealthed_undetected(id), allied) {
        (false, true) => StealthLook::VisibleFriendlyDetected,
        (false, false) => StealthLook::VisibleDetected,
        (true, true) => StealthLook::VisibleFriendly,
        (true, false) => StealthLook::Invisible,
    }
}
use rgenerals_sim::objects::ModuleData;
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
struct Look {
    look: StealthLook,
    /// `m_stealthOpacity`, `m_effectiveStealthOpacity` and the pulse phase.
    stealth_opacity: f32,
    opacity: f32,
    phase: f32,
    /// `m_secondMaterialPassOpacity`.
    heat: f32,
    /// A disguise transition drives the opacity this frame, whatever the look.
    fading: bool,
}
/// `VERY_TRANSPARENT_MATERIAL_PASS_OPACITY` and `MATERIAL_PASS_OPACITY_FADE_SCALAR`.
const VERY_TRANSPARENT: f32 = 0.001;
const HEAT_FADE: f32 = 0.8;
/// Each stealthy drawable's look, effective opacity and heat vision pass, stepped
/// once a logic frame (presentation only).
/// The second map holds the explicit drawable opacity of fading OCL creations.
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Stealth(
    std::collections::HashMap<u32, Look>,
    std::collections::HashMap<u32, f32>,
);
impl Stealth {
    /// The detector's and the hint's `setSecondMaterialPassOpacity(1)`, then
    /// StealthUpdate::update's pulse (`setEffectiveOpacity(0.5 + sin(phase) * 0.5)`,
    /// phase += 0.2) and `setStealthLook`, then `Drawable::draw`'s fade.
    pub fn step(&mut self, core: &rgenerals_sim::objects::World, local: Option<u32>) {
        self.0.retain(|id, _| core.object(*id).is_some());
        let now = core.tick();
        self.1 = core
            .objects()
            .filter_map(|o| Some((o.actor.id, o.drawable_opacity(now)?)))
            .collect();
        for o in core.objects() {
            let Some(friendly) = o.modules.iter().find_map(|m| match m {
                ModuleData::Stealth {
                    friendly_opacity, ..
                } => Some(*friendly_opacity),
                _ => None,
            }) else {
                continue;
            };
            let id = o.actor.id;
            // GameClientRandomValueReal(0, PI) stands in as a hash of the id.
            let phase = (id.wrapping_mul(2_654_435_761) >> 8) as f32 / (1 << 24) as f32
                * std::f32::consts::PI;
            let e = self.0.entry(id).or_insert(Look {
                look: StealthLook::None,
                stealth_opacity: 1.0,
                opacity: 1.0,
                phase,
                heat: 0.0,
                fading: false,
            });
            let mine = core.templates()[o.template].is_kind_of("MINE");
            for n in core.notices() {
                if let rgenerals_sim::objects::Notice::HeatVision { object, owner_only } = n
                    && *object == id
                    && (!owner_only || Some(o.actor.player) == local)
                {
                    e.heat = 1.0;
                }
            }
            let fade = core.disguise_fade(id);
            e.fading = fade.is_some();
            if mine {
                e.opacity = 0.0;
            } else if let Some(fade) = fade {
                // setEffectiveOpacity(opacity, opacity < 1 ? 0 : 1).
                e.stealth_opacity = if fade < 1.0 { 0.0 } else { 1.0 };
                e.opacity = e.stealth_opacity + fade * (1.0 - e.stealth_opacity);
            } else {
                e.opacity =
                    e.stealth_opacity + (0.5 + e.phase.sin() * 0.5) * (1.0 - e.stealth_opacity);
                e.phase += 0.2;
            }
            let look = stealth_look(core, local, o);
            if look != e.look {
                e.stealth_opacity = 1.0;
                e.heat = 0.0;
                match look {
                    StealthLook::VisibleFriendly | StealthLook::VisibleFriendlyDetected => {
                        e.stealth_opacity = friendly;
                        if look == StealthLook::VisibleFriendlyDetected && !mine {
                            e.heat = 1.0;
                        }
                    }
                    StealthLook::VisibleDetected if !mine => e.heat = 1.0,
                    _ => {}
                }
                e.look = look;
            }
        }
        for (id, e) in &mut self.0 {
            let dead = core.object(*id).is_some_and(|o| o.actor.health <= 0.0);
            e.heat = if dead || e.heat <= VERY_TRANSPARENT {
                0.0
            } else {
                e.heat * HEAT_FADE
            };
        }
    }
    /// The instance look: `[1 - getEffectiveOpacity, heat pass opacity, heat only, 0]`,
    /// the explicit drawable opacity times the stealth one. VISIBLE_DETECTED with a
    /// heat pass draws only that pass (RINFO_OVERRIDE_ADDITIONAL_PASSES_ONLY).
    pub fn look(&self, id: u32) -> [f32; 4] {
        let explicit = self.1.get(&id).copied().unwrap_or(1.0);
        let Some(e) = self.0.get(&id) else {
            return [1.0 - explicit, 0.0, 0.0, 0.0];
        };
        let opacity = explicit
            * if e.look == StealthLook::None && !e.fading {
                1.0
            } else {
                e.opacity
            };
        let only = e.look == StealthLook::VisibleDetected && e.heat != 0.0;
        [1.0 - opacity, e.heat, f32::from(u8::from(only)), 0.0]
    }
    /// `Drawable::draw`'s `setShadowsEnabled(look != STEALTHLOOK_VISIBLE_DETECTED)`.
    pub fn shadowless(&self, id: u32) -> bool {
        self.0
            .get(&id)
            .is_some_and(|e| e.look == StealthLook::VisibleDetected)
    }
    pub fn reset(&mut self) {
        self.0.clear();
    }
}
/// `Drawable::getSelectionColor` of a `flashAsSelected`: TintEnvelope::play(color,
/// 0, 4) reaches the saturated color on its first update, holds one more while
/// switching to decay, then loses a quarter per frame. A capture flashes the
/// capturer's house color; a selection flashes white, or the owner's house color
/// with GameData's SelectionFlashHouseColor (No in stock data).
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
    let color = match capturer {
        Some(capturer) => house(player, capturer),
        None => [1.0; 3],
    };
    if color == crate::ghost::NO_HOUSE {
        return [0.0; 3];
    }
    // Drawable::saturateRGB.
    let factor = player.control_bar.selection_flash_saturation;
    color.map(|c| (c * factor - factor * 0.5) * scale)
}
/// Whether the local player sees `o`'s disguise: neutrals and enemies of its owner
/// while still active (`changeVisualDisguise`, InGameUI's mouse-over).
pub fn sees_disguise(player: &Playback, o: &rgenerals_sim::objects::Object) -> bool {
    let core = player.world.core();
    core.disguised_as(o.actor.id).is_some()
        && player.local.is_some_and(|l| {
            !core.player_defeated(l)
                && core.player_relationship(o.actor.player, l)
                    != rgenerals_sim::players::Relationship::Allies
        })
}
/// The player whose color and name `o` shows the local player: a seen disguise's.
pub fn apparent_owner(player: &Playback, o: &rgenerals_sim::objects::Object) -> u32 {
    let core = player.world.core();
    sees_disguise(player, o)
        .then(|| core.disguised_player(o.actor.id))
        .flatten()
        // A container's getApparentControllingPlayer (a hidden stealth garrison).
        .or_else(|| core.apparent_owner(o.actor.id, player.local))
        .unwrap_or(o.actor.player)
}
/// The owner's resolved lobby color, falling back to local blue/opposed red for
/// scenarios without a lobby; map players keep their materials.
pub fn house(player: &Playback, owner: u32) -> [f32; 3] {
    house_of(&player.control_bar, player.local, owner)
}
/// The house color a model wears (W3DModelDraw's m_hexColor): on a night map the
/// player's night color (getNightIndicatorColor), else its color.
pub fn model_house(player: &Playback, owner: u32, night: bool) -> [f32; 3] {
    match player.control_bar.night_house_colors.get(&owner) {
        Some(c) if night => c.map(|v| v as f32 / 255.0),
        _ => house(player, owner),
    }
}
pub fn house_of(
    bar: &rgenerals_scenario::templates::ControlBar,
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
    } else if owner < rgenerals_sim::objects::MAP_PLAYER_BASE {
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
pub fn message_text(r: &rgenerals_sim::objects::MessageRecord) -> String {
    use rgenerals_sim::objects::Message;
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
        Message::CreateTeam { hotkey, objects } => format!(
            "CREATE TEAM {hotkey} [{}]",
            objects
                .iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(" ")
        ),
        Message::SelectTeam { hotkey } => format!("SELECT TEAM {hotkey}"),
        Message::AddTeam { hotkey } => format!("ADD TEAM {hotkey}"),
        Message::RemoveFromSelectedGroup { objects } => format!(
            "DESELECT [{}]",
            objects
                .iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(" ")
        ),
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
        Message::DoSalvage { position } => {
            format!("SALVAGE AT {:.0} {:.0}", position[0], position[1])
        }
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
        Message::DoCheer => "CHEER".into(),
        Message::ToggleOvercharge => "TOGGLE OVERCHARGE".into(),
        Message::QueueUpgrade { upgrade } => format!("QUEUE UPGRADE {upgrade}"),
        Message::CancelUpgrade { upgrade } => format!("CANCEL UPGRADE {upgrade}"),
        Message::DoRepair { target } => format!("REPAIR #{target}"),
        Message::Dock { target } => format!("DOCK {target}"),
        Message::GetRepaired { target } => format!("GET_REPAIRED {target}"),
        Message::GetHealed { target } => format!("GET_HEALED {target}"),
        Message::SwitchWeapons { slot } => format!("SWITCH_WEAPONS {slot}"),
        Message::SetMineClearingDetail => "SET_MINE_CLEARING_DETAIL".into(),
        Message::Exit { object } => format!("EXIT {object}"),
        Message::DoWeaponAtLocation { slot, position, .. } => {
            format!("DO_WEAPON {slot} AT {:.0},{:.0}", position[0], position[1])
        }
        Message::DoWeaponAtObject { slot, target, .. } => format!("DO_WEAPON {slot} AT {target}"),
        Message::DoWeapon { slot, .. } => format!("DO_WEAPON {slot}"),
        Message::Enter { target } => format!("ENTER #{target}"),
        Message::Evacuate => "EVACUATE".into(),
        Message::ExecuteRailedTransport => "EXECUTE_RAILED_TRANSPORT".into(),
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
        Message::PlaceBeacon { position } => {
            format!("PLACE BEACON {:.0} {:.0}", position[0], position[1])
        }
        Message::RemoveBeacon => "REMOVE BEACON".into(),
        Message::SetBeaconText { text } => format!("BEACON TEXT {text:?}"),
        Message::SetReplayCamera { target, .. } => format!("REPLAY CAMERA {target:?}"),
        Message::SelfDestruct { transfer } => format!(
            "SELF DESTRUCT{}",
            if *transfer { " (TRANSFER)" } else { "" }
        ),
    };
    format!("T{} P{} {}", r.tick, r.player, body)
}

#[cfg(test)]
mod tint_tests {
    use super::*;
    /// Local integration: a Spy Drone keeps an enemy Pathfinder detected. Its owner sees
    /// it pulse between FriendlyOpacityMin (30%) and full with the heat vision pass
    /// renewed by each scan (VISIBLE_FRIENDLY_DETECTED); the drone's player sees only
    /// the heat vision pass (VISIBLE_DETECTED).
    #[test]
    fn stock_detected_pathfinder_pulses_for_its_owner_and_glows_for_the_enemy() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id, player, unit, x| {
            serde_json::json!({
                "id": id, "player": player, "unit": unit, "position": [x, 500.0, 0.0],
                "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
            })
        };
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES,
            "seed": 1, "tick_limit": 200,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [object(1, 1, "AmericaInfantryPathfinder", 600.0),
                object(2, 2, "AmericaVehicleSpyDrone", 660.0)],
            "messages": [],
            "construction": {"players": [{"player": 1, "money": 0}, {"player": 2, "money": 0}], "shroud_disabled": false}
        })).unwrap();
        let mut player = crate::playback::Playback::new(prepared, false);
        player.local = Some(1);
        let mut enemy = Stealth::default();
        let (mut owner_looks, mut enemy_looks) = (vec![], vec![]);
        for _ in 0..120 {
            player.single_step();
            enemy.step(player.world.core(), Some(2));
            owner_looks.push(player.stealth.look(1));
            enemy_looks.push(enemy.look(1));
        }
        let late = &owner_looks[60..];
        let clear: Vec<f32> = late.iter().map(|l| l[0]).collect();
        assert!(
            clear.iter().all(|c| (0.0..=0.7 + 1e-4).contains(c)),
            "{clear:?}"
        );
        assert!(
            clear.iter().any(|c| *c > 0.5) && clear.iter().any(|c| *c < 0.2),
            "{clear:?}"
        );
        assert!(late.iter().all(|l| l[2] == 0.0));
        // A scan every DetectionRate (15 frames) renews the pass, fading by 0.8 a frame.
        let heat: Vec<f32> = late.iter().map(|l| l[1]).collect();
        assert!(heat.iter().any(|h| (h - 0.8).abs() < 1e-4), "{heat:?}");
        assert!(heat.iter().all(|h| *h > 0.03), "{heat:?}");
        let late = &enemy_looks[60..];
        assert!(
            late.iter()
                .all(|l| l[0] == 0.0 && l[1] > 0.03 && l[2] == 1.0),
            "{late:?}"
        );
    }
    /// Local integration of StealthUpdate::disguiseAsObject and changeVisualDisguise: a
    /// Bomb Truck disguised as player 2's Humvee shows player 2 the Humvee in player 2's
    /// color; its owner keeps seeing the truck in its own color.
    #[test]
    fn stock_disguised_bomb_truck_passes_for_the_copied_players_humvee() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id, player, unit, x| {
            serde_json::json!({
                "id": id, "player": player, "unit": unit, "position": [x, 800.0, 40.0],
                "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
            })
        };
        let message =
            |tick, message| serde_json::json!({"tick": tick, "player": 1, "message": message});
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES,
            "seed": 1, "tick_limit": 200,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            // canDoSpecialPowerAtObject: the Humvee must be in the truck's sight.
            "objects": [object(1, 1, "GLAVehicleBombTruck", 1150.0),
                object(2, 2, "AmericaVehicleHumvee", 1400.0)],
            "messages": [
                message(1, serde_json::json!({"type": "create_selected_group", "new_group": true, "objects": [1]})),
                message(2, serde_json::json!({"type": "do_special_power_at_object", "power": "SpecialAbilityDisguiseAsVehicle", "target": 2, "source": null})),
            ],
            "construction": {"players": [{"player": 1, "money": 0}, {"player": 2, "money": 0}], "shroud_disabled": true}
        })).unwrap();
        let mut player = crate::playback::Playback::new(prepared, false);
        while player.world.tick() < 150 {
            player.single_step();
        }
        let truck = player.world.core().object(1).unwrap().clone();
        assert_eq!(player.world.core().disguised_player(1), Some(2));
        player.local = Some(2);
        assert!(sees_disguise(&player, &truck));
        assert_eq!(apparent_owner(&player, &truck), 2);
        assert!(crate::terrain::model_key(&player, &truck).starts_with("AmericaVehicleHumvee"));
        player.local = Some(1);
        assert!(!sees_disguise(&player, &truck));
        assert_eq!(apparent_owner(&player, &truck), 1);
        assert!(crate::terrain::model_key(&player, &truck).starts_with("GLAVehicleBombTruck"));
    }
    /// Synthetic: a translucent object and a heat-only one gain copies and skip their
    /// own draw; an opaque one with a heat pass keeps it.
    #[test]
    fn stealth_looks_expand_into_copies() {
        let mut instances = vec![bytemuck::Zeroable::zeroed(); 3];
        let looks: [[f32; 4]; 3] = [
            [0.4, 0.0, 0.0, 0.0],
            [0.0, 0.5, 1.0, 0.0],
            [0.0, 0.5, 0.0, 0.0],
        ];
        for (i, look) in instances.iter_mut().zip(looks) {
            let i: &mut crate::terrain::Instance = i;
            i.look = look;
        }
        let (all, copies) = crate::model::stealth_copies(&instances);
        assert_eq!(copies, [(0, 0, 3), (1, 1, 4), (1, 2, 5)]);
        let codes: Vec<f32> = all.iter().map(|i| i.look[3]).collect();
        assert_eq!(codes, [1.0, 1.0, 0.0, 2.0, 3.0, 3.0]);
        assert_eq!(all[3].look[0], 0.4);
        assert_eq!(all[4].look[1], 0.5);
    }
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

#[cfg(test)]
mod tests {
    use super::DISABLED_COLOR;
    /// Local integration: selecting a Ranger flashes it white, saturated by GameData's
    /// SelectionFlashSaturationFactor, for the TintEnvelope's four decay frames, then
    /// leaves it unlit while it stays selected; reselecting does not flash again.
    #[test]
    fn stock_selection_flashes_white_once() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 40,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [{
                "id": 1, "player": 1, "unit": "AmericaInfantryRanger", "position": [1000.0, 1000.0, 40.0],
                "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
            }],
            "messages": [
                {"tick": 10, "player": 1, "message": {"type": "create_selected_group", "new_group": true, "objects": [1]}},
                {"tick": 20, "player": 1, "message": {"type": "create_selected_group", "new_group": true, "objects": [1]}},
            ],
            "construction": {"players": [{"player": 1, "money": 0}], "shroud_disabled": true}
        })).unwrap();
        let mut player = crate::playback::Playback::new(prepared, false);
        assert_eq!(player.control_bar.selection_flash_saturation, 0.5);
        assert!(!player.control_bar.selection_flash_house_color);
        let mut lit = vec![];
        while player.world.tick() < 30 {
            player.single_step();
            let tint = super::selection_tint(&player, 1);
            assert!(tint[0] == tint[1] && tint[1] == tint[2]);
            if tint[0] != 0.0 {
                lit.push((player.world.tick(), tint[0]));
            }
        }
        // White saturated by 0.5: 1 * 0.5 - 0.25.
        let ticks: Vec<_> = lit.iter().map(|l| l.0).collect();
        let levels: Vec<_> = lit.iter().map(|l| l.1).collect();
        assert_eq!(levels, [0.25, 0.25, 0.1875, 0.125, 0.0625], "{lit:?}");
        assert!(ticks.windows(2).all(|w| w[1] == w[0] + 1) && ticks[0] <= 12);
    }

    /// Local integration: a Bomb Truck disguising as a Humvee fades out to nothing at the
    /// transition's midpoint, where its model swaps, and back in (StealthUpdate's
    /// `setEffectiveOpacity(|1 - 2 factor|)` while `m_transitioningToDisguise`).
    #[test]
    fn stock_bomb_truck_fades_through_its_disguise() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id, player, unit, x| {
            serde_json::json!({
                "id": id, "player": player, "unit": unit, "position": [x, 800.0, 40.0],
                "module_tags": null, "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
            })
        };
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 200,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            // canDoSpecialPowerAtObject: the Humvee must be in the truck's sight.
            "objects": [object(1, 1, "GLAVehicleBombTruck", 1150.0),
                object(2, 2, "AmericaVehicleHumvee", 1330.0)],
            "messages": [
                {"tick": 1, "player": 1, "message": {"type": "create_selected_group", "new_group": true, "objects": [1]}},
                {"tick": 100, "player": 1, "message": {"type": "do_special_power_at_object", "power": "SpecialAbilityDisguiseAsVehicle", "target": 2, "source": null}},
            ],
            "construction": {"players": [{"player": 1, "money": 0}, {"player": 2, "money": 0}], "shroud_disabled": true}
        })).unwrap();
        let mut player = crate::playback::Playback::new(prepared, false);
        let mut fades = vec![];
        while player.world.tick() < 200 {
            player.single_step();
            let core = player.world.core();
            if let Some(fade) = core.disguise_fade(1) {
                let disguised = core.disguised_as(1).is_some();
                fades.push((core.tick(), fade, disguised, player.stealth.look(1)[0]));
            }
        }
        assert!(fades.len() > 10, "{fades:?}");
        let ticks: Vec<_> = fades.iter().map(|f| f.0).collect();
        assert!(ticks.windows(2).all(|w| w[1] == w[0] + 1), "{fades:?}");
        // Fading out on the truck's own model, then in on the Humvee's.
        let low = (fades.iter()).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
        assert!(low.1 < 0.1, "{fades:?}");
        assert!(fades.first().unwrap().1 > 0.9 && fades.last().unwrap().1 > 0.9);
        for f in &fades {
            if f.0 != low.0 {
                assert_eq!(f.2, f.0 > low.0, "{fades:?}");
            }
            assert!((f.3 - (1.0 - f.1)).abs() < 1e-5, "{fades:?}");
        }
    }

    /// Local integration: selecting an Overlord carrying its Battle Bunker flashes the
    /// bunker too (OverlordContain::clientVisibleContainedFlashAsSelected).
    #[test]
    fn stock_selected_overlord_flashes_its_bunker() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let select = |tick| {
            serde_json::json!({"tick": tick, "player": 1, "message":
            {"type": "create_selected_group", "new_group": true, "objects": [1]}})
        };
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 700,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [{
                "id": 1, "player": 1, "unit": "ChinaTankOverlord", "position": [1000.0, 1000.0, 40.0],
                "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
            }],
            "messages": [
                select(1),
                {"tick": 2, "player": 1, "message": {"type": "queue_upgrade", "upgrade": "Upgrade_ChinaOverlordBattleBunker"}},
                {"tick": 3, "player": 1, "message": {"type": "destroy_selected_group"}},
                select(600),
            ],
            "construction": {"players": [{"player": 1, "money": 5000}], "shroud_disabled": true},
        })).unwrap();
        let mut player = crate::playback::Playback::new(prepared, false);
        let mut flashed = vec![];
        while player.world.tick() < 610 {
            player.single_step();
            let core = player.world.core();
            for o in core.objects() {
                let id = o.actor.id;
                if id != 1
                    && super::selection_tint(&player, id) != [0.0; 3]
                    && !flashed.contains(&id)
                {
                    flashed.push(id);
                }
            }
        }
        let core = player.world.core();
        let bunker: Vec<_> = core
            .objects()
            .map(|o| o.actor.id)
            .filter(|&id| core.contained_by(id) == Some(1))
            .collect();
        assert_eq!(bunker.len(), 1);
        assert_eq!(flashed, bunker);
    }

    /// Local integration: the Tank general's Frenzy puts a temporary FRENZY_ONE bonus
    /// on a Battlemaster, so TINT_STATUS_FRENZY tints it FRENZY_COLOR, reached over the
    /// envelope's 30 attack frames; the far Battlemaster stays untinted.
    #[test]
    fn stock_frenzied_battlemaster_takes_the_frenzy_tint() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id, at: [f32; 2]| {
            serde_json::json!({
                "id": id, "player": 1, "unit": "Tank_ChinaTankBattleMaster",
                "position": [at[0], at[1], 0.0], "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
            })
        };
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 200,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [object(900, [1100.0, 700.0]), object(901, [1900.0, 1100.0])],
            "messages": [], "map_objects": true,
            "skirmish": {"money": 10000, "players": [
                {"player": 1, "template": "FactionChinaTankGeneral", "start": 1},
                {"player": 2, "template": "FactionAmerica", "start": 2}]},
        }))
        .unwrap();
        let script = serde_json::json!([{"player": 1, "difficulty": "normal", "groups": [],
        "scripts": [{
            "name": "China Frenzy Fire", "active": true, "one_shot": true, "easy": true,
            "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
            "conditions": [[{"type": "true"}]],
            "actions": [{"type": "team_use_command_button_on_nearest_type",
                "team": "teamplayer0", "ability": "Command_Frenzy",
                "object_type": "Tank_ChinaTankBattleMaster"}],
            "false_actions": [],
        }]}]);
        let mut player = crate::playback::Playback::new(prepared, false);
        player
            .world
            .core_mut()
            .enable_scripts(serde_json::from_value(script).unwrap())
            .unwrap();
        let mut first = None;
        while player.world.tick() < 150 {
            player.single_step();
            if first.is_none() && player.world.core().frenzied(900) {
                first = Some(player.world.tick());
            }
        }
        let first = first.expect("the near Battlemaster is frenzied");
        assert!(first + 31 < 150);
        let tint = player.tints.color(900);
        let expected = [0.2, -0.2, -0.2];
        assert!(
            (0..3).all(|i| (tint[i] - expected[i]).abs() < 1e-4),
            "{tint:?}"
        );
        assert_eq!(player.tints.color(901), [0.0; 3]);
        // A loaded save keeps the tint (Drawable::xfer's m_colorTintEnvelope and
        // m_prevTintStatus) instead of attacking it again.
        let world = player.world.core().save();
        let tints = serde_json::to_value(&player.tints).unwrap();
        player.load(&world).unwrap();
        player.tints = serde_json::from_value(tints).unwrap();
        player.single_step();
        let tint = player.tints.color(900);
        assert!(
            (0..3).all(|i| (tint[i] - expected[i]).abs() < 1e-4),
            "{tint:?}"
        );
    }

    /// Local integration: Microwave Tanks' subdual hits set the Patriot's
    /// TINT_STATUS_GAINING_SUBDUAL_DAMAGE until a heal step after they drive off
    /// (SubdualDamageHelper's countdown restarts at each hit). Subdued, it is disabled,
    /// so DARK_GRAY_DISABLED_COLOR takes precedence; recovered, the tint is released.
    #[test]
    fn stock_subdual_hits_tint_until_the_heal_starts() {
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
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 1800,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [
                object(1, 2, "AmericaPowerPlant", [1000.0, 750.0]),
                object(2, 2, "AmericaPatriotBattery", [800.0, 450.0]),
                object(3, 1, "AmericaTankMicrowave", [500.0, 430.0]),
                object(4, 1, "AmericaTankMicrowave", [500.0, 470.0]),
            ],
            "messages": [
                message(0, serde_json::json!({"type": "create_selected_group", "new_group": true, "objects": [3, 4]})),
                message(1, serde_json::json!({"type": "do_attack_object", "target": 2})),
                message(900, serde_json::json!({"type": "do_move_to", "position": [150.0, 450.0, 0.0]})),
            ],
            "construction": {"players": [{"player": 1, "money": 0}, {"player": 2, "money": 0}], "shroud_disabled": true}
        }))
        .unwrap();
        let mut player = crate::playback::Playback::new(prepared, false);
        let (mut gained, mut healed) = (None, None);
        while player.world.tick() < 1800 {
            player.single_step();
            let (core, now) = (player.world.core(), player.world.tick());
            match (core.gaining_subdual(2), gained, healed) {
                (true, None, _) => gained = Some(now),
                (false, Some(_), None) => healed = Some(now),
                _ => {}
            }
            // Each heal step and hit is a status edge that replays the disabled
            // envelope from its current color, so it hovers near the gray.
            if now == 800 {
                let tint = player.tints.color(2);
                assert!(
                    (0..3).all(|i| (tint[i] - DISABLED_COLOR[i]).abs() < 0.05),
                    "{tint:?}"
                );
            }
        }
        let (gained, healed) = (gained.unwrap(), healed.unwrap());
        assert!(gained < 300 && healed > 900, "{gained} {healed}");
        assert_eq!(player.tints.color(2), [0.0; 3]);
    }

    /// Local integration: PropagandaTowerBehavior::doScan plays the Speaker Tower's
    /// PulseFX at the tower once per DelayBetweenUpdates.
    #[test]
    fn stock_speaker_tower_pulses_each_scan() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id, unit, y| {
            serde_json::json!({
                "id": id, "player": 1, "unit": unit, "position": [1000.0, y, 40.0],
                "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
            })
        };
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 400,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [object(1, "ChinaSpeakerTower", 1000.0), object(2, "ChinaPowerPlant", 700.0)],
            "messages": [],
            "construction": {"players": [{"player": 1, "money": 0}], "shroud_disabled": true}
        }))
        .unwrap();
        let mut player = crate::playback::Playback::new(prepared, false);
        let mut pulses = vec![];
        while player.world.tick() < 400 {
            player.single_step();
            let core = player.world.core();
            for e in core.effects() {
                if e.fx == "FX_PropagandaTowerPropagandaPulse" {
                    assert_eq!(e.object, Some(1));
                    // Hidden from others only while the tower is stealthed.
                    assert_eq!(e.concealed_by, [1]);
                    pulses.push(core.tick());
                }
            }
        }
        assert!(pulses.len() >= 2, "{pulses:?}");
        let gaps: Vec<u32> = pulses.windows(2).map(|w| w[1] - w[0]).collect();
        assert!(gaps.windows(2).all(|g| g[0] == g[1]), "{pulses:?}");
    }

    /// Local integration: a palm the Crusader topples is drawn tipping over along its
    /// ToppleUpdate transform, not just turning: it falls almost flat and bounces,
    /// playing its ToppleFX and BounceFX, and stops swaying. A toppled statue
    /// (ReorientToppledRubble) stands up again where its top fell.
    #[test]
    fn stock_toppled_palm_draws_its_tilt() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id, player, unit, x| {
            serde_json::json!({
                "id": id, "player": player, "unit": unit, "position": [x, 550.0, 40.0],
                "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
            })
        };
        let message =
            |tick, message| serde_json::json!({"tick": tick, "player": 1, "message": message});
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 300,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [object(1, 2, "TreePalm1", 700.0), object(2, 1, "AmericaTankCrusader", 600.0),
                serde_json::json!({"id": 3, "player": 1000, "unit": "StatueLenin",
                    "position": [700.0, 750.0, 40.0], "module_tags": null,
                    "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}}),
                serde_json::json!({"id": 4, "player": 1, "unit": "AmericaTankCrusader",
                    "position": [600.0, 750.0, 40.0], "module_tags": null,
                    "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}})],
            "messages": [
                message(1, serde_json::json!({"type": "create_selected_group", "new_group": true, "objects": [2]})),
                message(2, serde_json::json!({"type": "do_move_to", "position": [800.0, 550.0, 0.0]})),
                message(3, serde_json::json!({"type": "create_selected_group", "new_group": true, "objects": [4]})),
                message(4, serde_json::json!({"type": "do_move_to", "position": [800.0, 750.0, 0.0]})),
            ],
            "construction": {"players": [{"player": 1, "money": 0}, {"player": 2, "money": 0}],
                "shroud_disabled": true}
        }))
        .unwrap();
        let mut player = crate::playback::Playback::new(prepared, false);
        let mut upright = vec![];
        let mut fx = vec![];
        while player.world.tick() < 110 {
            player.single_step();
            let core = player.world.core();
            if let Some(m) = core.object_transform(1) {
                upright.push(m.0[2][2]);
            }
            fx.extend(
                core.effects()
                    .iter()
                    .filter(|e| e.object == Some(1))
                    .map(|e| e.fx.clone()),
            );
            if core.toppling(1) {
                assert!(!player.sway.swaying(1));
            }
        }
        // ToppleFX once as it starts, BounceFX on its hard bounce.
        assert_eq!(fx, ["FX_ToppleTree", "FX_TreeBounce"]);
        // ReorientToppledRubble: the dead statue stands upright again, moved out to
        // where its top fell.
        while player.world.tick() < 300 {
            player.single_step();
        }
        let core = player.world.core();
        let statue = core.object(3).unwrap();
        assert!(
            core.toppling(3) && statue.actor.health <= 0.0,
            "{} {} {:?}",
            core.toppling(3),
            statue.actor.health,
            core.object(4).map(|o| o.position)
        );
        let moved = (statue.position[0] - 700.0).hypot(statue.position[1] - 750.0);
        assert!(moved > 5.0, "{:?}", statue.position);
        assert_eq!(core.object_transform(3).unwrap().0[2][2], 1.0);
        assert_eq!(upright[0], 1.0);
        // It falls to just short of flat, then bounces back up before settling.
        let low = upright.iter().position(|&z| z < 0.15).expect("it falls");
        assert!(upright[low + 1] > upright[low], "{upright:?}");
    }
}
