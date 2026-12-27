//! Client-only W3DModelDraw condition selection and animation state transitions.
use rgenerals_sim::objects::{ConditionModel, DrawData};
use std::collections::BTreeMap;
pub mod debris;

/// W3DDefaultDraw: retail builds draw nothing with it (its test model loads only
/// under LOAD_TEST_ASSETS), so its objects stay undrawn.
#[cfg(test)]
pub const DEFAULT_DRAW: &str = "W3DDefaultDraw";
mod doors;
pub mod effects;
pub mod vehicle;
mod weapons;
/// BuildAssistant's TOTAL_FRAMES_TO_SELL_OBJECT / 2.
const SELL_ANIMATION_FRAMES: u32 = 45;

/// `SparseMatchFinder::findBestInfoSlow`: aliases are examined last first.
pub fn matched(draw: &DrawData, flags: &[&str]) -> Option<usize> {
    let flags: Vec<&str> = flags
        .iter()
        .copied()
        .filter(|f| !draw.ignore_conditions.iter().any(|i| i == f))
        .collect();
    let (mut best, mut yes_best, mut extra_best) = (None, 0, usize::MAX);
    for (index, state) in draw.condition_models.iter().enumerate() {
        for set in state.flags.iter().rev() {
            let yes = set.iter().filter(|f| flags.contains(&f.as_str())).count();
            let extra = set.len() - yes;
            if yes > yes_best || (yes == yes_best && extra < extra_best) {
                (best, yes_best, extra_best) = (Some(index), yes, extra);
            }
        }
    }
    best
}
#[derive(Clone, Copy, Debug)]
pub struct Metrics {
    pub fps: u32,
    pub frames: u32,
}
#[derive(Clone, Debug)]
pub struct Track {
    pub id: u32,
    pub current: Option<usize>,
    pub pending: Option<usize>,
    /// `m_nextStateAnimLoopDuration`: the completion time's share left for the state
    /// after a transition.
    next_duration: Option<u32>,
    pub animation: Option<usize>,
    playing: Option<String>,
    mode: String,
    paused: bool,
    resume_mode: String,
    pub revision: u32,
    pub frame: f32,
    pub multiplier: f32,
    /// Applied show/hide operations, retained while the same model is reused.
    pub visibility: Vec<(String, bool)>,
    /// Drawable overrides applied after condition visibility on every model.
    pub overrides: Vec<(String, bool)>,
    complete: bool,
    backwards: bool,
    random: u32,
    sell_phase: u8,
    pre_attack_slot: Option<usize>,
    plan_phase: Option<(u8, rgenerals_sim::objects::battle_plan::Status)>,
    /// The SpecialAbilityUpdate `setAnimationCompletionTime` last applied.
    ability_completion: Option<(u32, u32)>,
    /// MissileLauncherBuildingUpdate's door state last seen.
    door: Option<rgenerals_sim::objects::launcher::Door>,
    pub recoils: [Vec<effects::Recoil>; 3],
    fx_frame: u32,
    /// W3DTruckDraw/W3DTankDraw tires, treads and their systems.
    pub vehicle: vehicle::State,
    /// The last condition flags and the state they matched, reused while the
    /// flags repeat (presentation cost only).
    matched: Option<(Vec<String>, Option<usize>)>,
    /// W3DDebrisDraw's state of an animated debris object.
    debris: Option<debris::State>,
    /// W3DPoliceCarDraw's `m_curFrame` and its light color this frame.
    pub police: Option<(f32, [f32; 3])>,
    /// The FXFinal this frame's landing plays.
    pub debris_fx: Option<String>,
}
impl Track {
    fn new(id: u32) -> Self {
        Self {
            id,
            current: None,
            pending: None,
            next_duration: None,
            animation: None,
            playing: None,
            mode: "MANUAL".into(),
            paused: false,
            resume_mode: "LOOP".into(),
            revision: 0,
            frame: 0.0,
            multiplier: 1.0,
            visibility: vec![],
            overrides: vec![],
            complete: true,
            backwards: false,
            random: id.wrapping_add(0x9e3779b9).max(1),
            sell_phase: 0,
            pre_attack_slot: None,
            plan_phase: None,
            ability_completion: None,
            door: None,
            recoils: Default::default(),
            fx_frame: 0,
            vehicle: Default::default(),
            matched: None,
            debris: None,
            debris_fx: None,
            police: None,
        }
    }
    pub fn visibility(&self) -> impl Iterator<Item = &(String, bool)> {
        self.visibility.iter().chain(&self.overrides)
    }
    fn set_overrides(&mut self, overrides: &[(String, bool)]) {
        if self.overrides != overrides {
            self.overrides = overrides.to_vec();
            self.revision = self.revision.wrapping_add(1);
        }
    }
    // Presentation RNG, independent of the authoritative random streams.
    fn random(&mut self) -> u32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        self.random
    }
}
/// Inputs shared by every template's draw state for this accepted logic frame.
pub struct Inputs {
    conditions: Vec<rgenerals_sim::objects::Conditions>,
    motion: Vec<(bool, f32)>,
    selling: BTreeMap<u32, f32>,
    local: Option<u32>,
    vehicles: BTreeMap<u32, vehicle::Motion>,
    /// Each template's actor indices, in actor order.
    by_template: std::collections::HashMap<usize, Vec<usize>>,
    /// Each actor's index by object id.
    order: std::collections::HashMap<u32, usize>,
}
impl Inputs {
    pub fn new(
        world: &rgenerals_scenario::World,
        local: Option<u32>,
        sway: &crate::sway::Sway,
    ) -> Self {
        let core = world.core();
        let mut by_template = std::collections::HashMap::<usize, Vec<usize>>::new();
        let mut order = std::collections::HashMap::new();
        for (index, actor) in world.actors().iter().enumerate() {
            order.insert(actor.id, index);
            if let Some(o) = core.object(actor.id) {
                by_template.entry(o.template).or_default().push(index);
            }
        }
        Self {
            by_template,
            order,
            local,
            conditions: world.conditions().unwrap_or_default(),
            motion: crate::rifle::motion_inputs(world),
            selling: world.core().selling().into_iter().collect(),
            vehicles: vehicle::motions(world, sway),
        }
    }
}
/// A state's barrels of each weapon slot.
pub type Barrels = [Vec<effects::Barrel>; 3];
pub struct Binding {
    pub draw: DrawData,
    pub states: Vec<ConditionModel>,
    pub metrics: BTreeMap<String, Metrics>,
    pub tracks: Vec<Track>,
    pub templates: Vec<usize>,
    pub night: bool,
    /// The map's weather is SNOWY (`Object::friend_bindToDrawable` sets SNOW).
    pub snow: bool,
    /// W3DSupplyDraw::m_totalBones: the model's contiguous `<prefix>01..` bones.
    pub supply_bones: u32,
    /// W3DTankDraw's scrolling treads of each model (lowercase name).
    pub treads: BTreeMap<String, Vec<vehicle::Tread>>,
    /// Each state's weapon barrels on the first model asked for, found once.
    barrels: Vec<std::sync::OnceLock<(String, Barrels)>>,
    /// The GenericDebris model this binding animates and its AnimationSets
    /// (`debris::draw` made the states).
    pub debris: Option<String>,
    pub debris_sets: Vec<[String; 3]>,
    /// `getAttachToDrawableBoneOffset`: the AttachToBoneInAnotherModule bone's
    /// pristine translation in the drawable, cached once per module.
    pub attach_offset: Option<[f32; 3]>,
}
/// `getPristineBonePositionsForConditionState` counting: `<prefix>01`, `<prefix>02`, ...
/// up to the first missing bone (99 at most).
pub fn count_bones(model: &rgenerals_assets::w3d::LoadedModel, prefix: &str) -> u32 {
    let Ok(tree) = rgenerals_assets::w3d::animation::hierarchy(model) else {
        return 0;
    };
    (1..=99)
        .take_while(|i| {
            let name = format!("{prefix}{i:02}");
            tree.pivots
                .iter()
                .any(|p| p.name.eq_ignore_ascii_case(&name))
        })
        .count() as u32
}
impl Binding {
    pub fn new(
        draw: DrawData,
        metrics: BTreeMap<String, Metrics>,
        templates: Vec<usize>,
        night: bool,
    ) -> Self {
        let states: Vec<_> = draw
            .condition_models
            .iter()
            .chain(&draw.transitions)
            .cloned()
            .collect();
        Self {
            barrels: states.iter().map(|_| Default::default()).collect(),
            draw,
            states,
            metrics,
            tracks: vec![],
            templates,
            night,
            snow: false,
            supply_bones: 0,
            treads: BTreeMap::new(),
            debris: None,
            debris_sets: vec![],
            attach_offset: None,
        }
    }
    pub fn reset(&mut self) {
        self.tracks.clear();
    }
    /// The scrolling treads of a condition state's model.
    pub fn treads(&self, model: &str) -> &[vehicle::Tread] {
        self.treads
            .get(&model.to_ascii_lowercase())
            .map_or(&[], Vec::as_slice)
    }
    pub fn state<'a>(&'a self, track: &Track) -> Option<&'a ConditionModel> {
        track.current.map(|i| &self.states[i])
    }
    /// W3DModelDraw::validateWeaponBarrelInfo's barrels of the track's state on
    /// `model`; found once per state for the model first asked for.
    pub fn barrels(
        &self,
        track: &Track,
        model: &rgenerals_assets::w3d::LoadedModel,
    ) -> Option<std::borrow::Cow<'_, Barrels>> {
        let i = track.current?;
        let find = || std::array::from_fn(|slot| effects::barrels(model, &self.states[i], slot));
        let (name, barrels) = self.barrels[i].get_or_init(|| (model.name.clone(), find()));
        Some(if *name == model.name {
            std::borrow::Cow::Borrowed(barrels)
        } else {
            std::borrow::Cow::Owned(find())
        })
    }
    pub fn clip<'a>(&self, track: &'a Track) -> Option<&'a str> {
        track.playing.as_deref()
    }
    fn metrics(&self, track: &Track) -> Option<Metrics> {
        self.metrics.get(self.clip(track)?).copied()
    }
    /// `W3DModelDraw::xfer` on save: each drawable's animation progress as a fraction of
    /// its last frame, outside transition states.
    pub fn animation_fractions(&self) -> Vec<(u32, f32)> {
        self.tracks
            .iter()
            .filter(|t| {
                t.current
                    .is_some_and(|c| c < self.draw.condition_models.len())
            })
            .filter_map(|t| {
                let m = self.metrics(t)?;
                Some((t.id, t.frame / m.frames.saturating_sub(1).max(1) as f32))
            })
            .collect()
    }
    /// `W3DModelDraw::xfer` on load: the saved fraction of whatever animation the
    /// loaded state plays, keeping its mode.
    pub fn restore_fractions(&mut self, saved: &std::collections::HashMap<u32, f32>) {
        let metrics: Vec<_> = self.tracks.iter().map(|t| self.metrics(t)).collect();
        for (t, m) in self.tracks.iter_mut().zip(metrics) {
            let (Some(&fraction), Some(m)) = (saved.get(&t.id), m) else {
                continue;
            };
            let last = m.frames.saturating_sub(1) as f32;
            t.frame = (fraction * last).clamp(0.0, last);
            t.complete = (t.mode == "ONCE" && t.frame >= last)
                || (t.mode == "ONCE_BACKWARDS" && t.frame <= 0.0);
            t.revision = t.revision.wrapping_add(1);
        }
    }
    fn flag(&self, state: usize, flag: &str) -> bool {
        self.states[state].animation_flags.iter().any(|f| f == flag)
    }
    /// `adjustAnimation`: random clips, start-frame precedence and shared maintain flags.
    fn adjust(&self, track: &mut Track, previous: Option<usize>, fraction: Option<f32>) {
        let current = track.current.unwrap();
        let state = &self.states[current];
        let count = state.animations.len();
        let old = track.animation;
        track.animation = if count == 0 {
            None
        } else if count == 1 {
            Some(0)
        } else {
            let mut selected = track.random() as usize % count;
            if previous == Some(current) {
                while Some(selected) == old {
                    selected = track.random() as usize % count;
                }
            }
            Some(selected)
        };
        let Some(animation) = track.animation.and_then(|a| state.animations.get(a)) else {
            return;
        };
        let Some(metrics) = self.metrics.get(&animation.name).copied() else {
            return;
        };
        track.playing = Some(animation.name.clone());
        track.mode.clone_from(&state.animation_mode);
        let last = metrics.frames.saturating_sub(1) as f32;
        track.backwards = state.animation_mode.ends_with("BACKWARDS");
        track.frame = if track.backwards { last } else { 0.0 };
        if self.flag(current, "RANDOMSTART") {
            track.frame = (track.random() % metrics.frames.max(1)) as f32;
        } else if self.flag(current, "START_FRAME_FIRST") {
            track.frame = 0.0;
        } else if self.flag(current, "START_FRAME_LAST") {
            track.frame = last;
        } else if let (Some(previous), Some(fraction)) = (previous, fraction)
            && previous != current
            && state
                .animation_flags
                .iter()
                .any(|f| f.starts_with("MAINTAIN_FRAME_ACROSS_STATES") && self.flag(previous, f))
        {
            // Original REAL_TO_INT(prevAnimFraction * NumFrames - 1).
            track.frame = (fraction * metrics.frames as f32 - 1.0).trunc();
        }
        let [lo, hi] = state.speed_factor;
        track.multiplier = lo + (hi - lo) * (track.random() as f32 / u32::MAX as f32);
        track.complete = (track.mode == "ONCE" && track.frame >= last)
            || (track.mode == "ONCE_BACKWARDS" && track.frame <= 0.0);
    }
    /// `setModelState`, including duplicate pending requests and interruptible transitions.
    fn request(&self, track: &mut Track, mut requested: usize) -> bool {
        let mut pending = None;
        if let Some(current) = track.current {
            if (current == requested && track.pending.is_none()) || track.pending == Some(requested)
            {
                return false;
            }
            let new = &self.states[requested];
            let old = &self.states[current];
            if current != requested
                && new.finish_key.is_some()
                && new.finish_key == old.transition_key
                && !track.complete
            {
                track.pending = Some(requested);
                track.next_duration = None;
                return false;
            }
            if current != requested
                && let (Some(from), Some(to)) = (&old.transition_key, &new.transition_key)
                && let Some(transition) = self.states.iter().position(|s| {
                    s.transition
                        .as_ref()
                        .is_some_and(|p| &p.0 == from && &p.1 == to)
                })
            {
                pending = Some(requested);
                requested = transition;
            }
        }
        let previous = track.current;
        let fraction = self
            .metrics(track)
            .map(|m| track.frame.max(0.0) / m.frames.saturating_sub(1).max(1) as f32);
        if previous.is_none_or(|p| {
            !self.states[p]
                .model
                .eq_ignore_ascii_case(&self.states[requested].model)
        }) {
            // nukeCurrentRender dirties the pause latch when geometry changes.
            track.paused = false;
            track.visibility.clear();
            track.playing = None;
            track.frame = 0.0;
            track.complete = self.states[requested].model.is_empty();
            track.recoils = Default::default();
        }
        for (name, hidden) in &self.states[requested].hide_show {
            track.visibility.retain(|(n, _)| n != name);
            track.visibility.push((name.clone(), *hidden));
        }
        track.current = Some(requested);
        track.revision = track.revision.wrapping_add(1);
        track.pending = pending;
        track.next_duration = None;
        self.adjust(track, previous, fraction);
        true
    }
    /// `W3DModelDraw::setAnimationCompletionTime`: in a transition with a plain state
    /// after it, the frames split by the two states' first clips' natural durations,
    /// the second share kept for when the transition completes.
    fn set_completion(&self, track: &mut Track, frames: u32) {
        let natural = |state: usize| {
            let a = self.states[state].animations.first()?;
            let m = self.metrics.get(&a.name)?;
            (m.fps > 0).then(|| m.frames as f32 * 1000.0 / m.fps as f32)
        };
        if let (Some(current), Some(next)) = (track.current, track.pending)
            && self.states[current].transition.is_some()
            && self.states[next].transition.is_none()
            && let (Some(t1), Some(t2)) = (natural(current), natural(next))
        {
            let first = ((frames as f32 * t1) / (t1 + t2)).floor() as u32;
            self.set_duration(track, first);
            track.next_duration = Some(frames - first);
        } else {
            self.set_duration(track, frames);
        }
    }
    /// W3DModelDraw::setAnimationLoopDuration, including ceil to milliseconds.
    fn set_duration(&self, track: &mut Track, frames: u32) {
        track.next_duration = None;
        let Some(metrics) = self.metrics(track) else {
            return;
        };
        let desired = (frames as f32 * (1000.0 / 30.0)).ceil();
        let natural = metrics.frames as f32 * 1000.0 / metrics.fps as f32;
        if desired > 0.0 && natural > 0.0 {
            track.multiplier = natural / desired;
        }
    }
    /// setPauseAnimation: retain the frame and mode, but Set_Animation resets
    /// the rate multiplier and ping-pong direction on both pause edges.
    fn set_pause(&self, track: &mut Track, pause: bool) {
        if track.paused == pause {
            return;
        }
        track.paused = pause;
        let Some(metrics) = self.metrics(track) else {
            return;
        };
        if pause {
            track.resume_mode = std::mem::replace(&mut track.mode, "MANUAL".into());
        } else {
            track.mode = track.resume_mode.clone();
        }
        track.multiplier = 1.0;
        track.backwards = track.mode.ends_with("BACKWARDS");
        track.complete = (track.mode == "ONCE"
            && track.frame >= metrics.frames.saturating_sub(1) as f32)
            || (track.mode == "ONCE_BACKWARDS" && track.frame <= 0.0);
    }
    #[cfg(test)]
    pub fn step_track(&self, track: &mut Track, flags: &[&str], speed: f32) {
        self.step_track_duration(track, flags, speed, None, false);
    }
    fn step_track_duration(
        &self,
        track: &mut Track,
        flags: &[&str],
        speed: f32,
        duration: Option<(u32, bool)>,
        pause: bool,
    ) {
        let repeated = (track.matched.as_ref())
            .filter(|(last, _)| last.iter().map(String::as_str).eq(flags.iter().copied()));
        let found = match repeated {
            Some(&(_, found)) => found,
            None => {
                let found = matched(&self.draw, flags);
                track.matched = Some((flags.iter().map(|&f| f.into()).collect(), found));
                found
            }
        };
        let Some(requested) = found else {
            return;
        };
        let mut changed = self.request(track, requested);
        match duration {
            Some((frames, true)) => self.set_completion(track, frames),
            Some((frames, false)) => self.set_duration(track, frames),
            None => {}
        }
        self.set_pause(track, pause);
        if track.complete {
            if let Some(next) = track.pending.take() {
                let deferred = track.next_duration.take();
                changed |= self.request(track, next);
                if let Some(frames) = deferred {
                    self.set_duration(track, frames);
                }
            }
            if let Some(current) = track.current {
                let idle = track
                    .animation
                    .is_some_and(|a| self.states[current].animations[a].idle);
                if idle || self.flag(current, "RESTART_ANIM_WHEN_COMPLETE") {
                    self.adjust(track, Some(current), None);
                    changed = true;
                }
            }
        }
        if changed {
            return;
        }
        let Some(metrics) = self.metrics(track) else {
            return;
        };
        let state = self.state(track).unwrap();
        let distance = track
            .animation
            .and_then(|a| state.animations.get(a))
            .map_or(0.0, |a| a.distance);
        if distance > 0.0 && speed > 0.0 && metrics.fps > 0 {
            track.multiplier =
                metrics.frames as f32 * 30.0 * speed / (metrics.fps as f32 * distance);
        }
        let step = metrics.fps as f32 / 30.0 * track.multiplier;
        let last = metrics.frames.saturating_sub(1) as f32;
        match track.mode.as_str() {
            "MANUAL" => {}
            "LOOP" => {
                track.frame += step;
                if track.frame >= last {
                    track.frame -= last;
                }
                if track.frame >= last {
                    track.frame = 0.0;
                }
            }
            "LOOP_BACKWARDS" => {
                track.frame -= step;
                if track.frame < 0.0 {
                    track.frame += last;
                }
                if track.frame < 0.0 {
                    track.frame = last;
                }
            }
            "LOOP_PINGPONG" => {
                if !track.backwards {
                    track.frame += step;
                    if track.frame >= last {
                        track.frame = last * 2.0 - track.frame;
                        if track.frame >= last {
                            track.frame = last;
                        }
                        track.backwards = true;
                    }
                } else {
                    track.frame -= step;
                    if track.frame < 0.0 {
                        track.frame = -track.frame;
                        if track.frame >= last {
                            track.frame = 0.0;
                        }
                        track.backwards = false;
                    }
                }
            }
            "ONCE_BACKWARDS" => {
                track.frame = (track.frame - step).max(0.0);
                track.complete = track.frame <= 0.0;
            }
            _ => {
                track.frame = (track.frame + step).min(last);
                track.complete = track.frame >= last;
            }
        }
    }
    /// W3DModelDraw::doHideShowProjectileObjects. These operations persist on the
    /// current render object and Drawable overrides are reapplied afterwards.
    fn update_clip_visibility(&self, track: &mut Track, clips: [Option<(u32, u32)>; 3]) {
        let Some(state) = track.current.and_then(|i| self.states.get(i)) else {
            return;
        };
        let mut visibility = track.visibility.clone();
        for (slot, clip) in clips.into_iter().enumerate() {
            if !self.draw.projectile_feedback[slot] {
                continue;
            }
            let Some((remaining, maximum)) = clip.filter(|(r, m)| m >= r) else {
                continue;
            };
            let hidden = maximum - remaining;
            let explicit = &state.projectile_hide_show[slot];
            let count = if explicit.is_empty() { maximum } else { 1 };
            for index in 0..count {
                let name = if explicit.is_empty() {
                    format!("{}{:02}", state.projectile_launch[slot], index + 1)
                } else {
                    explicit.clone()
                };
                visibility.retain(|(n, _)| *n != name);
                visibility.push((name, index < hidden));
            }
        }
        if visibility != track.visibility {
            track.visibility = visibility;
            track.revision = track.revision.wrapping_add(1);
        }
    }
    /// W3DSupplyDraw::updateDrawModuleSupplyStatus: show the first
    /// ceil(total * current / max) numbered crate bones and hide the rest.
    fn update_supply_visibility(&self, track: &mut Track, maximum: i32, current: i32) {
        let Some(prefix) = &self.draw.supply_bone_prefix else {
            return;
        };
        if maximum <= 0 || self.supply_bones == 0 {
            return;
        }
        let total = self.supply_bones;
        let shown = ((total as f32 * (current as f32 / maximum as f32)).ceil() as u32).min(total);
        let mut visibility = track.visibility.clone();
        for index in 1..=total {
            let name = format!("{prefix}{index:02}");
            visibility.retain(|(n, _)| *n != name);
            visibility.push((name, index > shown));
        }
        if visibility != track.visibility {
            track.visibility = visibility;
            track.revision = track.revision.wrapping_add(1);
        }
    }
    pub fn step(&mut self, world: &rgenerals_scenario::World, inputs: &Inputs) {
        if let Some(model) = self.debris.clone() {
            return self.step_debris(world, &model);
        }
        let core = world.core();
        let Inputs {
            conditions,
            motion,
            selling,
            local,
            vehicles,
            by_template,
            order,
        } = inputs;
        let mut tracks = std::mem::take(&mut self.tracks);
        tracks.retain(|t| {
            core.object(t.id)
                .is_some_and(|o| self.templates.contains(&o.template))
        });
        let mut indices: Vec<usize> = (self.templates.iter())
            .filter_map(|t| by_template.get(t))
            .flatten()
            .copied()
            .collect();
        indices.sort_unstable();
        for index in indices {
            let actor = &world.actors()[index];
            let Some(object) = core.object(actor.id) else {
                continue;
            };
            let at = tracks
                .iter()
                .position(|t| t.id == actor.id)
                .unwrap_or_else(|| {
                    tracks.push(Track::new(actor.id));
                    tracks.len() - 1
                });
            let mut flags = vec![];
            let site = core
                .construction_report()
                .and_then(|r| r.sites.get(&actor.id));
            let sale = selling.get(&actor.id).copied();
            construction_flags(site, sale, &mut flags);
            // DozerAIUpdate defers visual damage until construction completes.
            match if site.is_some_and(|s| s.under_construction) {
                rgenerals_sim::objects::body::BodyDamage::Pristine
            } else {
                core.damage_state_at(actor.health, world.max_health(actor.id).max(1.0))
            } {
                rgenerals_sim::objects::body::BodyDamage::Pristine => {}
                rgenerals_sim::objects::body::BodyDamage::Damaged => flags.push("DAMAGED"),
                rgenerals_sim::objects::body::BodyDamage::ReallyDamaged => {
                    flags.push("REALLYDAMAGED")
                }
                rgenerals_sim::objects::body::BodyDamage::Rubble => flags.push("RUBBLE"),
            }
            // MinefieldBehavior: an empty mine shows its RUBBLE state.
            if core.mine_masked(actor.id) && !flags.contains(&"RUBBLE") {
                flags.push("RUBBLE");
            }
            if core.post_collapse(actor.id) {
                flags.retain(|f| *f != "RUBBLE");
                flags.push("POST_COLLAPSE");
            }
            // GarrisonContain::recalcApparentControllingPlayer: occupied, and its
            // first rider detected or its apparent owner the real one (a hidden
            // stealth garrison keeps the empty model for non-allies).
            if core.garrisonable(actor.id)
                && let Some(&first) = core.riders(actor.id).first()
                && (core.detected(first)
                    || core.apparent_owner(actor.id, *local) == Some(actor.player))
            {
                flags.push("GARRISONED");
            }
            if self.night {
                flags.push("NIGHT");
            }
            if self.snow {
                flags.push("SNOW");
            }
            flags.extend(core.module_flags(actor.id));

            for flag in rgenerals_sim::weapon_set::model_conditions(object.weapon_set_flags) {
                flags.push(flag);
            }
            if let Some(phase) = core
                .production_report()
                .and_then(|r| r.queues.get(&actor.id))
                .map(|q| &q.phase)
            {
                if phase.active {
                    flags.push("ACTIVELY_CONSTRUCTING");
                }
                if phase.complete {
                    flags.push("CONSTRUCTION_COMPLETE");
                }
                for (i, d) in phase.doors.iter().enumerate() {
                    if d.opened != 0 {
                        flags.push(doors::FLAGS[0][i]);
                    } else if d.wait_open != 0 {
                        flags.push(doors::FLAGS[1][i]);
                    } else if d.closed != 0 {
                        flags.push(doors::FLAGS[2][i]);
                    }
                }
            }
            let plan = core.battle_plan_state(actor.id);
            let plan_phase = plan.map(|(s, _)| (s.current, s.status));
            let plan_flag = plan.and_then(|(s, _)| {
                use rgenerals_sim::objects::battle_plan::Status::*;
                let row = match s.status {
                    Idle => return None,
                    Unpacking => 0,
                    Active => 1,
                    Packing => 2,
                };
                doors::PLANS[row]
                    .get(usize::from(s.current.checked_sub(1)?))
                    .copied()
            });
            if let Some(flag) = plan_flag {
                flags.push(flag);
            }
            if let Some((status, _)) = core.particle_cannon_state(actor.id) {
                use rgenerals_sim::objects::payload::CannonStatus::*;
                match status {
                    Preparing => flags.push("UNPACKING"),
                    AlmostReady | Ready | Firing | Postfire => flags.push("DEPLOYED"),
                    Packing => flags.push("PACKING"),
                    _ => {}
                }
            }
            // SpecialAbilityUpdate's packing, preparation and typing conditions.
            let ability = core.ability_conditions(actor.id);
            if let Some((a, _)) = ability {
                for (set, flag) in [
                    (a.unpacking, "UNPACKING"),
                    (a.packing, "PACKING"),
                    (a.firing_a, "FIRING_A"),
                    (a.raising_flag, "RAISING_FLAG"),
                ] {
                    if set {
                        flags.push(flag);
                    }
                }
            }
            flags.extend(core.model_flags(actor.id));
            let ability_completion = ability.and_then(|(_, c)| c);
            let door = core.launcher_animation(actor.id);
            if let Some(c) = conditions.get(index) {
                if c.jet_exhaust {
                    flags.push("JETEXHAUST");
                }
                if c.jet_afterburner {
                    flags.push("JETAFTERBURNER");
                }
                if c.special_damaged {
                    flags.push("SPECIAL_DAMAGED");
                }
                for (set, flag) in [
                    (c.loaded, "LOADED"),
                    (c.stunned_flailing, "STUNNED_FLAILING"),
                    (c.stunned, "STUNNED"),
                    (c.rappelling, "RAPPELLING"),
                    (c.panicking, "PANICKING"),
                    (c.freefall, "FREEFALL"),
                    (c.parachuting, "PARACHUTING"),
                ] {
                    if set {
                        flags.push(flag);
                    }
                }
                if let Some(open) = c
                    .spectre_door_open
                    .or(c.delivery_door_open)
                    .or(c.contain_door_open)
                {
                    flags.push(if open {
                        "DOOR_1_OPENING"
                    } else {
                        "DOOR_1_CLOSING"
                    });
                }
                if c.constructing {
                    flags.push("ACTIVELY_CONSTRUCTING");
                }
                if c.dying {
                    flags.push("DYING");
                }
                for (slot, phase) in c.weapons.iter().enumerate() {
                    use rgenerals_sim::objects::WeaponCondition;
                    let column = match phase {
                        WeaponCondition::None => continue,
                        WeaponCondition::Firing => 1,
                        WeaponCondition::Between => 2,
                        WeaponCondition::Reloading => 3,
                        WeaponCondition::PreAttack => 4,
                    };
                    flags.push(weapons::FLAGS[slot][0]);
                    flags.push(weapons::FLAGS[slot][column]);
                }
                if c.front_crushed {
                    flags.push("FRONTCRUSHED");
                }
                if c.second_life {
                    flags.push("SECOND_LIFE");
                }
                if c.over_water {
                    flags.push("OVER_WATER");
                }
                if c.back_crushed {
                    flags.push("BACKCRUSHED");
                }
            }
            let (moving, speed) = motion.get(index).copied().unwrap_or_default();
            if moving {
                flags.push("MOVING");
            }
            let sell_phase = sale.map_or(0, |p| if p > 0.0 { 1 } else { 2 });
            let pre_attack_slot = conditions.get(index).and_then(|c| {
                c.weapons
                    .iter()
                    .position(|p| *p == rgenerals_sim::objects::WeaponCondition::PreAttack)
            });
            let duration =
                if pre_attack_slot.is_some() && pre_attack_slot != tracks[at].pre_attack_slot {
                    conditions
                        .get(index)
                        .and_then(|c| c.pre_attack_frames)
                        .map(|f| (f, false))
                } else if plan_phase != tracks[at].plan_phase
                    && plan.is_some_and(|(s, _)| {
                        matches!(
                            s.status,
                            rgenerals_sim::objects::battle_plan::Status::Unpacking
                                | rgenerals_sim::objects::battle_plan::Status::Packing
                        )
                    })
                {
                    plan.map(|(_, duration)| (duration, false))
                } else if sell_phase != 0 && sell_phase != tracks[at].sell_phase {
                    Some((SELL_ANIMATION_FRAMES, false))
                } else if ability_completion.is_some()
                    && ability_completion != tracks[at].ability_completion
                {
                    // SpecialAbilityUpdate's setAnimationCompletionTime.
                    ability_completion.map(|(_, frames)| (frames, true))
                } else if let Some((state, frames)) = door
                    && Some(state) != tracks[at].door
                    && frames > 0
                {
                    // MissileLauncherBuildingUpdate::switchToState.
                    Some((frames, false))
                } else {
                    None
                };
            tracks[at].set_overrides(core.subobject_visibility(actor.id));
            let animate = should_animate(
                object.disabled_types(core.tick()),
                core.templates()[object.template].is_kind_of("PRODUCED_AT_HELIPAD"),
                self.draw.animations_require_power,
            );
            self.step_track_duration(&mut tracks[at], &flags, speed, duration, !animate);
            // DeployStyleAIUpdate's ManualDeployAnimations: Set_Animation(anim, frame)
            // on the MANUAL (un)packing clip, held at its last frame past the end.
            if let Some(frame) = core.deploy_animation_frame(actor.id)
                && let Some(m) = self.metrics(&tracks[at])
            {
                tracks[at].frame = (frame as f32).min(m.frames.saturating_sub(1) as f32);
                tracks[at].mode = "MANUAL".into();
            }
            if self.draw.projectile_feedback.iter().any(|enabled| *enabled) {
                self.update_clip_visibility(
                    &mut tracks[at],
                    std::array::from_fn(|slot| core.weapon_clip(actor.id, slot)),
                );
            }
            if let Some((maximum, current)) = core.warehouse_supply(actor.id) {
                self.update_supply_visibility(&mut tracks[at], maximum, current);
            }
            tracks[at].step_recoil(core.shots(), core.tick(), self.draw.recoil);
            if let Some(data) = &self.draw.vehicle {
                let model = self.state(&tracks[at]).map_or("", |s| s.model.as_str());
                let treads = self.treads(model);
                tracks[at].step_vehicle(data, vehicles.get(&actor.id), model, treads);
                if matches!(data, rgenerals_sim::objects::DrawVehicle::Truck(t) if t.police) {
                    self.step_police(&mut tracks[at]);
                }
            }
            tracks[at].pre_attack_slot = pre_attack_slot;
            tracks[at].sell_phase = sell_phase;
            tracks[at].plan_phase = plan_phase;
            tracks[at].ability_completion = ability_completion;
            tracks[at].door = door.map(|(state, _)| state);
        }
        // Mesh instance regions use actor order, even after a deletion or production.
        tracks.sort_by_key(|t| order.get(&t.id));
        self.tracks = tracks;
    }
}

impl Binding {
    /// `W3DPoliceCarDraw::doDrawModule`: the current clip's frame advances a quarter
    /// frame per draw from a random start and wraps; the light's color follows it.
    fn step_police(&self, track: &mut Track) {
        let frames = self.metrics(track).map(|m| m.frames as f32);
        let (mut frame, _) = track.police.unwrap_or_else(|| {
            // GameClientRandomValueReal(0, 10).
            (track.random() as f32 / u32::MAX as f32 * 10.0, [0.0; 3])
        });
        if let Some(frames) = frames {
            frame += 0.25;
            if frame > frames - 1.0 {
                frame = 0.0;
            }
            // Set_Animation(anim, m_curFrame).
            track.frame = frame;
            track.mode = "MANUAL".into();
        }
        track.police = Some((frame, police_color(frame)));
    }
}
/// The police light's diffuse color at a clip frame.
pub fn police_color(f: f32) -> [f32; 3] {
    if f < 3.0 {
        [1.0, 0.5, 0.0]
    } else if f < 6.0 {
        [1.0, 0.0, 0.0]
    } else if f < 7.0 {
        [1.0, 0.5, 0.0]
    } else if f < 9.0 {
        [0.5 + (9.0 - f) / 4.0, 0.0, (f - 5.0) / 6.0]
    } else if f < 12.0 {
        [0.0, 0.0, 1.0]
    } else if f <= 14.0 {
        [(f - 11.0) / 3.0, (f - 11.0) / 3.0, (14.0 - f) / 2.0]
    } else {
        [0.0; 3]
    }
}

/// Drawable::getShouldAnimate: OBJECT_STATUS_SCRIPT_UNPOWERED pauses a draw that
/// considers power, before any disable is looked at.
fn should_animate(
    disabled: rgenerals_sim::objects::DisabledTypes,
    helipad: bool,
    consider_power: bool,
) -> bool {
    if consider_power && disabled.script_underpowered {
        return false;
    }
    let stopped = disabled.hacked
        || disabled.paralyzed
        || disabled.emp
        || disabled.subdued
        || disabled.unmanned;
    !((!helipad && stopped) || (consider_power && disabled.underpowered))
}

/// Construction flags persist on an interrupted site. Selling adds the scaffold
/// flags, then clears them and sets SOLD at the positive-to-zero crossing.
fn construction_flags(
    site: Option<&rgenerals_sim::construction::Site>,
    sale: Option<f32>,
    flags: &mut Vec<&str>,
) {
    if site.is_some_and(|s| s.awaiting) {
        flags.push("AWAITING_CONSTRUCTION");
    }
    if let Some(percent) = sale {
        if percent > 0.0 {
            flags.extend(["PARTIALLY_CONSTRUCTED", "ACTIVELY_BEING_CONSTRUCTED"]);
        } else {
            flags.push("SOLD");
        }
    } else if let Some(site) = site {
        if site.partial {
            flags.push("PARTIALLY_CONSTRUCTED");
        }
        if site.active {
            flags.push("ACTIVELY_BEING_CONSTRUCTED");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn state(flags: &[&str], clip: &str, mode: &str) -> ConditionModel {
        ConditionModel {
            flags: vec![flags.iter().map(|s| (*s).into()).collect()],
            model: "TEST".into(),
            animations: vec![rgenerals_sim::objects::DrawAnimation {
                name: clip.into(),
                idle: false,
                distance: 0.0,
            }],
            animation_mode: mode.into(),
            ..Default::default()
        }
    }
    fn binding(states: Vec<ConditionModel>, transitions: Vec<ConditionModel>) -> Binding {
        let metrics = states
            .iter()
            .chain(&transitions)
            .flat_map(|s| &s.animations)
            .map(|a| (a.name.clone(), Metrics { fps: 30, frames: 5 }))
            .collect();
        Binding::new(
            DrawData {
                condition_models: states,
                transitions,
                ..Default::default()
            },
            metrics,
            vec![],
            false,
        )
    }
    /// Source-derived numbered racks hide from the front, while an explicit
    /// group hides after any spent round; model changes clear the old operations.
    #[test]
    fn projectile_feedback_tracks_slots_reloads_and_model_changes() {
        let mut normal = state(&[], "idle", "LOOP");
        normal.projectile_launch = ["rack".into(), "unused".into(), "third".into()];
        normal.projectile_hide_show[2] = "missile".into();
        let mut damaged = normal.clone();
        damaged.flags = vec![vec!["DAMAGED".into()]];
        damaged.model = "DAMAGED".into();
        damaged.projectile_launch[0] = "brokenrack".into();
        let mut b = binding(vec![normal, damaged], vec![]);
        b.draw.projectile_feedback = [true, false, true];
        let mut t = Track::new(1);
        b.step_track(&mut t, &[], 0.0);
        let clips = [Some((2, 4)), Some((0, 8)), Some((1, 2))];
        b.update_clip_visibility(&mut t, clips);
        assert_eq!(
            t.visibility,
            [
                ("rack01".into(), true),
                ("rack02".into(), true),
                ("rack03".into(), false),
                ("rack04".into(), false),
                ("missile".into(), true)
            ]
        );
        let revision = t.revision;
        b.update_clip_visibility(&mut t, clips);
        assert_eq!(
            t.revision, revision,
            "unchanged clips reuse the sampled pose"
        );
        b.update_clip_visibility(&mut t, [Some((0, 4)), None, Some((0, 2))]);
        assert!(t.visibility.iter().all(|(_, hide)| *hide));
        b.update_clip_visibility(&mut t, [Some((4, 4)), None, Some((2, 2))]);
        assert!(t.visibility.iter().all(|(_, hide)| !*hide));
        b.step_track(&mut t, &["DAMAGED"], 0.0);
        b.update_clip_visibility(&mut t, clips);
        assert!(t.visibility.iter().all(|(n, _)| !n.starts_with("rack")));
        assert_eq!(t.visibility[0], ("brokenrack01".into(), true));
        let before = t.visibility.clone();
        b.update_clip_visibility(&mut t, [Some((i32::MAX as u32, 0)), None, None]);
        assert_eq!(
            t.visibility, before,
            "unlimited clips do not generate rack entries"
        );
        t.set_overrides(&[("missile".into(), false)]);
        assert_eq!(t.visibility().last(), Some(&("missile".into(), false)));
    }
    /// Source-derived W3DSupplyDraw: ceil(total * current / max) crates stay shown.
    #[test]
    fn supply_draw_shows_the_remaining_fraction_of_crate_bones() {
        let mut b = binding(vec![state(&[], "idle", "LOOP")], vec![]);
        b.draw.supply_bone_prefix = Some("SUP".into());
        b.supply_bones = 4;
        let mut t = Track::new(1);
        b.step_track(&mut t, &[], 0.0);
        let shown = |t: &Track| t.visibility.iter().filter(|(_, hide)| !*hide).count();
        b.update_supply_visibility(&mut t, 400, 400);
        assert_eq!(shown(&t), 4);
        assert_eq!(t.visibility[0], ("SUP01".into(), false));
        b.update_supply_visibility(&mut t, 400, 101);
        assert_eq!(shown(&t), 2, "ceil keeps a partial crate");
        assert_eq!(t.visibility[2], ("SUP03".into(), true));
        b.update_supply_visibility(&mut t, 400, 0);
        assert_eq!(shown(&t), 0);
    }
    /// Stock data: the SupplyDock's second draw module is the W3DSupplyDraw crate
    /// pile, whose model numbers its SUP crate bones contiguously and draws per-actor
    /// vertices.
    #[test]
    fn stock_supply_dock_draws_its_crate_pile() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let scenario = serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES,
            "seed": 1, "tick_limit": 1,
            "objects": [{"id": 1, "player": 1, "unit": "SupplyDock",
                "position": [100.0, 100.0, 0.0], "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}}],
            "messages": [],
        });
        let prepared = rgenerals_scenario::load_value(vfs, scenario).unwrap();
        let pile = prepared
            .control_bar
            .additional_draws
            .get("SupplyDock")
            .and_then(|d| d.iter().find(|d| d.supply_bone_prefix.is_some()))
            .expect("W3DSupplyDraw module");
        assert_eq!(pile.supply_bone_prefix.as_deref(), Some("SUP"));
        assert!(pile.model.eq_ignore_ascii_case("ZBSupplyDK_B"));
        let model = rgenerals_assets::w3d::load(vfs, "art/w3d/zbsupplydk_b.w3d").unwrap();
        let bones = count_bones(&model, "SUP");
        assert!(bones > 1, "{bones} crate bones");
        // 64 crate meshes exceed an instance hide mask: the pile poses per actor.
        assert!(
            crate::prepare_model_anim(vfs, &model, pile, &mut Default::default(), false).is_some()
        );
        assert!(
            crate::terrain::hidden_meshes(&model, &[("SUP01".to_owned(), true)])
                .iter()
                .any(|h| *h)
        );
    }
    /// Drawable::getShouldAnimate's type exceptions and power precedence.
    #[test]
    fn disable_types_preserve_helipad_and_power_precedence() {
        use rgenerals_sim::objects::DisabledTypes as D;
        let cases = [
            D {
                hacked: true,
                ..D::default()
            },
            D {
                paralyzed: true,
                ..D::default()
            },
            D {
                emp: true,
                ..D::default()
            },
            D {
                subdued: true,
                ..D::default()
            },
            D {
                unmanned: true,
                ..D::default()
            },
        ];
        for disabled in cases {
            for power in [false, true] {
                assert!(!should_animate(disabled, false, power));
                assert!(should_animate(disabled, true, power));
            }
            let both = D {
                underpowered: true,
                ..disabled
            };
            assert!(
                !should_animate(both, false, false),
                "power opt-out cannot bypass another disable"
            );
            assert!(
                !should_animate(both, true, true),
                "helipad exception cannot bypass required power"
            );
            assert!(should_animate(both, true, false));
        }
        for helipad in [false, true] {
            assert!(should_animate(D::default(), helipad, true));
            let power = D {
                underpowered: true,
                ..D::default()
            };
            assert!(!should_animate(power, helipad, true));
            assert!(should_animate(power, helipad, false));
            // OBJECT_STATUS_SCRIPT_UNPOWERED pauses power-considering draws, even
            // a helicopter's.
            let script = D {
                script_underpowered: true,
                ..D::default()
            };
            assert!(!should_animate(script, helipad, true));
            assert!(should_animate(script, helipad, false));
        }
    }
    /// setPauseAnimation switches to MANUAL before completion handling, retaining
    /// the frame and restoring each mode. Set_Animation resets rate/direction.
    #[test]
    fn pauses_retain_frames_modes_and_pending_transitions() {
        for mode in [
            "LOOP",
            "ONCE",
            "LOOP_BACKWARDS",
            "ONCE_BACKWARDS",
            "LOOP_PINGPONG",
        ] {
            let mut moving = state(&[], "test.clip", mode);
            moving.speed_factor = [0.5, 0.5];
            let b = binding(vec![moving], vec![]);
            let mut t = Track::new(1);
            b.step_track(&mut t, &[], 0.0);
            b.step_track(&mut t, &[], 0.0);
            let frame = t.frame;
            b.step_track_duration(&mut t, &[], 0.0, None, true);
            assert_eq!(
                (t.frame, t.mode.as_str(), t.multiplier),
                (frame, "MANUAL", 1.0)
            );
            for _ in 0..8 {
                b.step_track_duration(&mut t, &[], 0.0, None, true);
            }
            assert_eq!(t.frame, frame);
            b.step_track_duration(&mut t, &[], 0.0, None, false);
            assert_eq!(t.mode, mode);
            assert_ne!(t.frame, frame);
            assert_eq!(t.multiplier, 1.0);
        }
        let mut once = state(&[], "test.once", "ONCE");
        once.transition_key = Some("once".into());
        let mut wait = state(&["MOVING"], "test.move", "LOOP");
        wait.finish_key = Some("once".into());
        let b = binding(vec![once, wait], vec![]);
        let mut t = Track::new(2);
        for _ in 0..5 {
            b.step_track(&mut t, &[], 0.0);
        }
        assert!(t.complete);
        // doDrawModule pauses before checking an endpoint for completion.
        b.step_track_duration(&mut t, &[], 0.0, None, true);
        b.step_track_duration(&mut t, &["MOVING"], 0.0, None, true);
        assert_eq!((t.current, t.pending, t.frame), (Some(0), Some(1), 4.0));
        b.step_track_duration(&mut t, &["MOVING"], 0.0, None, false);
        assert_eq!((t.current, t.pending, t.frame), (Some(1), None, 0.0));
    }
    /// nukeCurrentRender resets the latch, while changing clips on an existing
    /// render object can restart playback even while the pause latch stays set.
    #[test]
    fn pause_latch_is_dirtied_only_by_geometry_replacement() {
        let normal = state(&[], "test.normal", "LOOP");
        let hurt = state(&["DAMAGED"], "test.hurt", "LOOP");
        let mut rubble = state(&["RUBBLE"], "test.rubble", "LOOP");
        rubble.model = "OTHER".into();
        let b = binding(vec![normal, hurt, rubble], vec![]);
        let mut t = Track::new(3);
        b.step_track_duration(&mut t, &[], 0.0, None, true);
        assert_eq!(t.mode, "MANUAL");
        b.step_track_duration(&mut t, &["DAMAGED"], 0.0, None, true);
        b.step_track_duration(&mut t, &["DAMAGED"], 0.0, None, true);
        assert_eq!((t.mode.as_str(), t.frame), ("LOOP", 1.0));
        b.step_track_duration(&mut t, &["RUBBLE"], 0.0, None, true);
        b.step_track_duration(&mut t, &["RUBBLE"], 0.0, None, true);
        assert_eq!((t.mode.as_str(), t.frame), ("MANUAL", 0.0));
    }
    /// Source-derived W3DModelDraw::setAnimationCompletionTime: in a transition toward
    /// a plain state the frames split by the two clips' natural durations; the
    /// transition plays its share and the next state takes the rest once it starts.
    /// A plain loop duration (setAnimationLoopDuration) keeps the whole time.
    #[test]
    fn completion_time_splits_over_a_transition() {
        let mut idle = state(&[], "test.idle", "LOOP");
        idle.transition_key = Some("idle".into());
        let mut unpack = state(&["UNPACKING"], "test.unpack", "ONCE");
        unpack.transition_key = Some("unpack".into());
        let mut transition = state(&[], "test.turn", "ONCE");
        transition.flags.clear();
        transition.transition = Some(("idle".into(), "unpack".into()));
        let b = binding(vec![idle, unpack], vec![transition]);
        // 5 frames at 30 fps: 166.67 ms natural; 30 frames are 1000 ms.
        let share = (5.0 * 1000.0 / 30.0) / 1000.0;
        let mut t = Track::new(7);
        b.step_track(&mut t, &[], 0.0);
        b.step_track_duration(&mut t, &["UNPACKING"], 0.0, Some((60, true)), false);
        assert_eq!(
            (t.current, t.pending, t.next_duration),
            (Some(2), Some(1), Some(30))
        );
        assert!((t.multiplier - share).abs() < 1e-6, "{}", t.multiplier);
        while t.current == Some(2) {
            b.step_track(&mut t, &["UNPACKING"], 0.0);
        }
        assert_eq!((t.current, t.next_duration), (Some(1), None));
        assert!((t.multiplier - share).abs() < 1e-6, "{}", t.multiplier);
        let mut t = Track::new(7);
        b.step_track(&mut t, &[], 0.0);
        b.step_track_duration(&mut t, &["UNPACKING"], 0.0, Some((60, false)), false);
        assert_eq!(t.next_duration, None);
        assert!(
            (t.multiplier - share / 2.0).abs() < 1e-6,
            "{}",
            t.multiplier
        );
    }
    /// Source-derived setModelState/doDrawModule: duplicate pending requests do not
    /// restart a transition; wait-to-finish retains the old pose and is interruptible.
    #[test]
    fn keyed_transitions_wait_for_completion_and_can_be_interrupted() {
        let mut idle = state(&[], "test.idle", "LOOP");
        idle.transition_key = Some("idle".into());
        let mut fire = state(&["FIRING_A"], "test.fire", "ONCE");
        fire.transition_key = Some("fire".into());
        let mut between = state(&["BETWEEN_FIRING_SHOTS_A"], "unused", "ONCE");
        between.animations.clear();
        between.finish_key = Some("fire".into());
        let mut transition = state(&[], "test.turn", "ONCE");
        transition.flags.clear();
        transition.transition = Some(("idle".into(), "fire".into()));
        let b = binding(
            vec![
                idle,
                fire,
                between,
                state(&["DAMAGED"], "test.hurt", "LOOP"),
            ],
            vec![transition],
        );
        let mut t = Track::new(7);
        b.step_track(&mut t, &[], 0.0);
        b.step_track(&mut t, &["FIRING_A"], 0.0);
        assert_eq!((t.current, t.pending, t.frame), (Some(4), Some(1), 0.0));
        for frame in 1..=4 {
            b.step_track(&mut t, &["FIRING_A"], 0.0);
            assert_eq!(
                (t.current, t.pending, t.frame),
                (Some(4), Some(1), frame as f32)
            );
        }
        b.step_track(&mut t, &["FIRING_A"], 0.0);
        assert_eq!((t.current, t.pending, t.frame), (Some(1), None, 0.0));
        for frame in 1..=4 {
            b.step_track(&mut t, &["BETWEEN_FIRING_SHOTS_A"], 0.0);
            assert_eq!(
                (t.current, t.pending, t.frame),
                (Some(1), Some(2), frame as f32)
            );
        }
        b.step_track(&mut t, &["BETWEEN_FIRING_SHOTS_A"], 0.0);
        assert_eq!((t.current, t.pending, t.frame), (Some(2), None, 4.0));
        assert_eq!(
            b.clip(&t),
            Some("test.fire"),
            "an empty animation list leaves the render animation running"
        );
        b.step_track(&mut t, &[], 0.0);
        b.step_track(&mut t, &["FIRING_A"], 0.0);
        assert_eq!(t.pending, Some(1));
        b.step_track(&mut t, &["DAMAGED"], 0.0);
        assert_eq!(
            (t.current, t.pending, b.clip(&t)),
            (Some(3), None, Some("test.hurt"))
        );
    }
    /// Source-derived Animatable3DObjClass::Compute_Current_Frame, including the
    /// repeated endpoint and the original oversized-delta fallback.
    #[test]
    fn animation_modes_wrap_at_last_frame_and_preserve_reverse_endpoints() {
        for (mode, expected) in [
            ("LOOP", vec![0.0, 1.0, 2.0, 3.0, 0.0, 1.0]),
            ("LOOP_BACKWARDS", vec![4.0, 3.0, 2.0, 1.0, 0.0, 3.0]),
            ("ONCE", vec![0.0, 1.0, 2.0, 3.0, 4.0, 4.0]),
            ("ONCE_BACKWARDS", vec![4.0, 3.0, 2.0, 1.0, 0.0, 0.0]),
            (
                "LOOP_PINGPONG",
                vec![0.0, 1.0, 2.0, 3.0, 4.0, 3.0, 2.0, 1.0, 0.0, 1.0],
            ),
        ] {
            let b = binding(vec![state(&[], "test.anim", mode)], vec![]);
            let mut t = Track::new(1);
            for frame in expected {
                b.step_track(&mut t, &[], 0.0);
                assert_eq!(t.frame, frame, "{mode}");
            }
        }
        // W3DModelDraw::xfer: a load restores a finished ONCE animation's last frame.
        let mut b = binding(vec![state(&[], "test.anim", "ONCE")], vec![]);
        let mut t = Track::new(1);
        for _ in 0..6 {
            b.step_track(&mut t, &[], 0.0);
        }
        b.tracks.push(t);
        let saved = b.animation_fractions();
        assert_eq!(saved, [(1, 1.0)]);
        let mut fresh = Track::new(1);
        b.step_track(&mut fresh, &[], 0.0);
        b.tracks = vec![fresh];
        b.restore_fractions(&saved.into_iter().collect());
        assert_eq!((b.tracks[0].frame, b.tracks[0].complete), (4.0, true));
        let mut s = state(&[], "test.anim", "LOOP");
        s.speed_factor = [20.0; 2];
        let b = binding(vec![s], vec![]);
        let mut t = Track::new(1);
        b.step_track(&mut t, &[], 0.0);
        b.step_track(&mut t, &[], 0.0);
        assert_eq!(
            t.frame, 0.0,
            "large deltas reset after a single subtraction"
        );
    }
    /// Source-derived adjustAnimation flag precedence, preserve-frame fraction,
    /// movement-rate scaling and persistent show/hide state on a reused model.
    #[test]
    fn animation_flags_movement_and_model_reuse_keep_original_precedence() {
        let mut idle = state(&[], "test.idle", "MANUAL");
        idle.animation_flags = vec![
            "START_FRAME_LAST".into(),
            "MAINTAIN_FRAME_ACROSS_STATES".into(),
        ];
        idle.hide_show = vec![("parent".into(), true)];
        let mut moving = state(&["MOVING"], "test.run", "LOOP");
        moving.animation_flags = vec!["MAINTAIN_FRAME_ACROSS_STATES".into()];
        moving.animations[0].distance = 30.0;
        moving.hide_show = vec![("child".into(), false)];
        let mut damaged = moving.clone();
        damaged.flags = vec![vec!["MOVING".into(), "DAMAGED".into()]];
        damaged.animation_flags.push("START_FRAME_FIRST".into());
        let mut b = binding(vec![idle, moving, damaged], vec![]);
        b.metrics.get_mut("test.run").unwrap().frames = 10;
        let mut t = Track::new(1);
        b.step_track(&mut t, &[], 0.0);
        assert_eq!(t.frame, 4.0);
        b.step_track(&mut t, &["MOVING"], 1.0);
        assert_eq!(t.frame, 9.0, "REAL_TO_INT(fraction * NumFrames - 1)");
        assert_eq!(
            t.visibility,
            [("parent".into(), true), ("child".into(), false)]
        );
        b.step_track(&mut t, &["MOVING", "DAMAGED"], 1.0);
        assert_eq!(
            t.frame, 0.0,
            "explicit start frame overrides maintained phase"
        );
        b.step_track(&mut t, &["MOVING", "DAMAGED"], 1.0);
        assert!((t.frame - 1.0 / 3.0).abs() < 0.00001);
        let revision = t.revision;
        t.set_overrides(&[("parent".into(), false)]);
        assert_ne!(t.revision, revision, "an upgrade invalidates a static pose");
        let revision = t.revision;
        t.set_overrides(&[("parent".into(), false)]);
        assert_eq!(
            t.revision, revision,
            "unchanged overrides keep the cache valid"
        );
        b.states[0].model = "OTHER".into();
        b.step_track(&mut t, &[], 0.0);
        assert_eq!(
            t.visibility,
            [("parent".into(), true)],
            "a new render model resets visibility"
        );
        assert_eq!(
            t.visibility().cloned().collect::<Vec<_>>(),
            [("parent".into(), true), ("parent".into(), false)],
            "persistent upgrades apply after a replacement model's condition state"
        );
    }
    /// Source-derived adjustAnimation avoids the previous idle entry, including
    /// weighted duplicate entries, and restarts at the requested speed range.
    #[test]
    fn completed_idle_animations_choose_a_different_entry_without_touching_world_rng() {
        let mut s = state(&[], "test.idle", "ONCE");
        s.animations[0].idle = true;
        s.animations.push(s.animations[0].clone());
        s.speed_factor = [0.5, 1.5];
        let b = binding(vec![s], vec![]);
        let mut t = Track::new(3);
        b.step_track(&mut t, &[], 0.0);
        let first = t.animation;
        for _ in 0..20 {
            b.step_track(&mut t, &[], 0.0);
            if t.animation != first {
                break;
            }
        }
        assert_ne!(first, t.animation);
        assert_eq!(b.clip(&t), Some("test.idle"));
        assert!((0.5..=1.5).contains(&t.multiplier));
    }
}
