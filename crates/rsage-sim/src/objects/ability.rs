//! `SpecialAbilityUpdate`: a unit walks to its target, unpacks, prepares, triggers the
//! effect (capture, hacks, cash theft), optionally repeats it, then packs up. DISABLED_HACKED
//! lives here too. See docs/ATTACK.md#special-abilities.
use super::*;
use crate::special_power::Target;

/// `SpecialAbilityUpdateModuleData`, durations in frames.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct AbilityData {
    pub power: String,
    pub start_range: f32,
    pub abort_range: f32,
    pub unpack: u32,
    pub pack: u32,
    pub variation: f32,
    pub preparation: u32,
    /// PersistentPrepTime: nonzero repeats the trigger this often.
    pub persistent: u32,
    pub effect_duration: u32,
    pub award_xp: i32,
    /// -1: AwardXPForTriggering.
    pub skill_points: i32,
    pub flee_range: f32,
    pub flip_after_pack: bool,
    pub flip_after_unpack: bool,
    pub skip_packing_with_no_target: bool,
    pub persistence_requires_recharge: bool,
}
/// SPECIAL_ABILITY_HUGE_DISTANCE.
const HUGE_DISTANCE: f32 = 10_000_000.0;
/// `SpecialAbilityUpdate::PackingState`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Packing {
    None,
    Packed,
    Unpacking,
    Unpacked,
    Packing,
}
/// An active SpecialAbilityUpdate (`m_active`) and its module slot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ability {
    pub slot: usize,
    pub target: Option<u32>,
    pub position: Option<[f32; 3]>,
    pub prep_frames: u32,
    pub anim_frames: u32,
    pub packing: Packing,
    pub within_range: bool,
    pub no_target: bool,
    /// `m_facingInitiated`: facing completes the next frame (no turn is ported).
    pub facing: bool,
}
/// The SpecialPowerTypes this update ports.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    InfantryCapture,
    LotusCapture,
    HackerDisable,
    VehicleHack,
    StealCash,
}
fn kind_of(name: &str) -> Option<Kind> {
    Some(match name {
        "SPECIAL_INFANTRY_CAPTURE_BUILDING" => Kind::InfantryCapture,
        "SPECIAL_BLACKLOTUS_CAPTURE_BUILDING" => Kind::LotusCapture,
        "SPECIAL_HACKER_DISABLE_BUILDING" => Kind::HackerDisable,
        "SPECIAL_BLACKLOTUS_DISABLE_VEHICLE_HACK" => Kind::VehicleHack,
        "SPECIAL_BLACKLOTUS_STEAL_CASH_HACK" => Kind::StealCash,
        _ => return None,
    })
}
impl World {
    fn power_kind(&self, power: &str) -> &str {
        self.retained
            .special_powers
            .get(power)
            .map_or("", |p| p.kind.as_str())
    }
    /// The object's SpecialAbilityUpdate slot for `power`, if its kind is ported.
    pub(super) fn ability_slot(&self, id: u32, power: &str) -> Option<usize> {
        kind_of(self.power_kind(power))?;
        self.object(id)?.modules.iter().position(
            |m| matches!(m, ModuleData::SpecialAbility { data, .. } if data.power == power),
        )
    }
    /// `ActionManager::canDoSpecialPowerAtObject` for the ported ability kinds (the
    /// source's readiness is checked by the caller; shroud is not checked).
    pub(super) fn can_do_ability_at(&self, id: u32, power: &str, target: u32) -> bool {
        let (Some(o), Some(t)) = (self.object(id), self.object(target)) else {
            return false;
        };
        if Self::effectively_dead(t) {
            return false;
        }
        let kind = |k: &str| self.templates[t.template].is_kind_of(k);
        let enemies = relationship_enemies(o.actor.player, t.actor.player);
        let allies = o.actor.player == t.actor.player;
        let hidden = self.stealthed_undetected(target);
        let constructing = self.under_construction_site(target);
        match kind_of(self.power_kind(power)) {
            Some(Kind::HackerDisable) => {
                kind("STRUCTURE") && enemies && kind("CAPTURABLE") && !kind("REBUILD_HOLE")
            }
            // canCaptureBuilding.
            Some(Kind::InfantryCapture | Kind::LotusCapture) => {
                !kind("IMMUNE_TO_CAPTURE")
                    && kind("STRUCTURE")
                    && !constructing
                    && !t.sold
                    && (enemies || (kind("CAPTURABLE") && !allies))
                    && !hidden
                    && !(self.garrisonable(target) && !self.riders(target).is_empty())
            }
            // canDisableVehicleViaHacking.
            Some(Kind::VehicleHack) => {
                !kind("AIRCRAFT")
                    && !self.airborne_target(target)
                    && enemies
                    && kind("VEHICLE")
                    && !hidden
                    && self.riders(target).iter().all(|&r| {
                        self.object(r)
                            .is_none_or(|r| relationship_enemies(o.actor.player, r.actor.player))
                    })
            }
            // canStealCashViaHacking.
            Some(Kind::StealCash) => {
                !constructing
                    && enemies
                    && kind("CASH_GENERATOR")
                    && kind("CAPTURABLE")
                    && !kind("REBUILD_HOLE")
                    && !hidden
            }
            None => false,
        }
    }
    fn airborne_target(&self, id: u32) -> bool {
        self.object(id).is_some_and(|o| {
            o.position[2] - self.ground_height(o.position[0], o.position[1]) > 9.0
                && self.templates[o.template].is_kind_of("AIRCRAFT")
        })
    }
    /// `SpecialAbilityUpdate::initiateIntentToDoSpecialPower`.
    pub(super) fn initiate_ability(&mut self, id: u32, slot: usize, target: Target) {
        let index = self.index(id).unwrap();
        let ModuleData::SpecialAbility { data, .. } =
            &self.objects[index].as_ref().unwrap().modules[slot]
        else {
            return;
        };
        let data = data.clone();
        self.command(id, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
            ai.idle(view, id, rng, effects, ctx, false, false, CommandSource::Ai)
        });
        let (target_id, position) = match target {
            Target::Object(t) => (Some(t), None),
            Target::At(p, _) => (None, Some(p)),
            Target::None => (None, None),
        };
        let no_target = target_id.is_none() && position.is_none();
        let unpacked = data.unpack == 0 || no_target && data.skip_packing_with_no_target;
        // One ability runs at a time: starting one replaces (onExit) the running one.
        let o = self.objects[index].as_mut().unwrap();
        o.ability = Some(Ability {
            slot,
            target: target_id,
            position,
            prep_frames: 0,
            anim_frames: 0,
            packing: if unpacked {
                Packing::Unpacked
            } else {
                Packing::Packed
            },
            within_range: false,
            no_target,
            facing: false,
        });
    }
    /// The started abilities, once a frame.
    pub(super) fn update_special_abilities(&mut self) {
        let now = self.tick;
        let active: Vec<usize> = (0..self.objects.len())
            .filter(|&i| {
                self.objects[i]
                    .as_ref()
                    .is_some_and(|o| o.ability.is_some() && !o.disabled(now))
            })
            .collect();
        for index in active {
            self.update_special_ability(index);
        }
    }
    /// `SpecialAbilityUpdate::update`.
    fn update_special_ability(&mut self, index: usize) {
        let o = self.objects[index].as_ref().unwrap();
        let Some(mut a) = o.ability else {
            return;
        };
        let ModuleData::SpecialAbility { data, .. } = &o.modules[a.slot] else {
            return;
        };
        let data = data.clone();
        let Some(kind) = kind_of(self.power_kind(&data.power)) else {
            return;
        };
        let id = o.actor.id;
        if Self::effectively_dead(o)
            || o.ai
                .as_ref()
                .is_none_or(|ai| ai.last_source() != Some(CommandSource::Ai))
        {
            self.exit_ability(index);
            return;
        }
        // handlePackingProcessing.
        if a.anim_frames > 0 {
            a.anim_frames -= 1;
            if a.anim_frames > 0 {
                self.store_ability(index, a);
                return;
            }
            match a.packing {
                Packing::Unpacking => {
                    if data.flip_after_unpack {
                        self.flip(id);
                    }
                    a.packing = Packing::Unpacked;
                }
                Packing::Packing => {
                    if data.flip_after_pack {
                        self.flip(id);
                    }
                    self.finish_ability(index, &a, &data);
                    return;
                }
                _ => {}
            }
        }
        let player = self.objects[index].as_ref().unwrap().actor.player;
        let mut abort = false;
        if let Some(t) = a.target.and_then(|t| self.object(t)) {
            let hidden = self.stealthed_undetected(t.actor.id);
            abort = Self::effectively_dead(t)
                || match kind {
                    Kind::InfantryCapture | Kind::LotusCapture | Kind::HackerDisable => {
                        // Captured by a colleague; a hidden target before preparation ends.
                        t.actor.player == player || hidden && a.prep_frames != 0
                    }
                    Kind::StealCash => hidden && a.prep_frames != 0,
                    Kind::VehicleHack => hidden,
                };
        }
        if abort
            || self.objects[index]
                .as_ref()
                .unwrap()
                .special_powers
                .is_empty()
        {
            self.command(id, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
                ai.idle(view, id, rng, effects, ctx, false, false, CommandSource::Ai)
            });
            self.exit_ability(index);
            return;
        }
        let persistent_recharge = data.persistent > 0 && data.persistence_requires_recharge;
        if a.prep_frames != 0 {
            // Persistence that requires recharge freezes the countdown until it is ready.
            let ready = !persistent_recharge
                || self
                    .special_power_status(id, &data.power)
                    .is_some_and(|s| s.0);
            if ready {
                a.prep_frames -= 1;
            }
            if a.prep_frames == 0 {
                self.trigger_ability(index, &a, &data, kind);
                if data.persistent > 0 {
                    a.prep_frames = data.persistent;
                    if data.persistence_requires_recharge {
                        self.recharge_ability(id, &data.power);
                    }
                } else if !self.end_ability(index, &mut a, &data) {
                    return;
                }
            } else if !self.continue_preparation(index, &a, &data, kind)
                && !self.end_ability(index, &mut a, &data)
            {
                return;
            }
        } else if self.within_start_range(index, &a, &data) {
            a.within_range = true;
            if !a.facing {
                // startFacing: the AI goes idle to turn.
                a.facing = true;
                self.command(id, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
                    ai.idle(view, id, rng, effects, ctx, false, false, CommandSource::Ai)
                });
                self.store_ability(index, a);
                return;
            }
            if a.packing == Packing::Packed
                && !(data.skip_packing_with_no_target && a.no_target)
                && data.unpack > 0
            {
                a.packing = Packing::Unpacking;
                a.anim_frames = self.pack_frames(data.unpack, data.variation);
            } else if a.packing == Packing::Unpacked {
                self.start_preparation(index, &mut a, &data, kind);
                if a.prep_frames == 0 {
                    self.trigger_ability(index, &a, &data, kind);
                    if persistent_recharge {
                        a.prep_frames = data.persistent;
                        self.recharge_ability(id, &data.power);
                    } else if !self.end_ability(index, &mut a, &data) {
                        return;
                    }
                }
            }
        } else if self.objects[index]
            .as_ref()
            .unwrap()
            .ai
            .as_ref()
            .is_some_and(Ai::is_idle)
        {
            // approachTarget.
            let goal = match (a.target.and_then(|t| self.object(t)), a.position) {
                (Some(t), _) => Some(t.position),
                (None, p) => p,
            };
            if let Some(goal) = goal {
                self.group_move_to_position(&[id], goal, CommandSource::Ai);
            }
        }
        self.store_ability(index, a);
    }
    fn store_ability(&mut self, index: usize, a: Ability) {
        if let Some(o) = self.objects[index].as_mut().filter(|o| o.ability.is_some()) {
            o.ability = Some(a);
        }
    }
    fn flip(&mut self, id: u32) {
        let angle = self
            .partition
            .as_ref()
            .and_then(|p| p.entry(id))
            .map_or(0.0, |e| e.angle);
        let _ = self.set_orientation(id, angle + std::f32::consts::PI);
    }
    /// `GameLogicRandomValueReal(1 - factor, 1 + factor)` scaled time.
    fn pack_frames(&mut self, frames: u32, variation: f32) -> u32 {
        let v = self.random.logic.real(1.0 - variation, 1.0 + variation);
        (frames as f32 * v) as u32
    }
    /// endPreparation, then startPacking or finishAbility. False once the ability ended.
    fn end_ability(&mut self, index: usize, a: &mut Ability, data: &AbilityData) -> bool {
        let pack = a.packing == Packing::Unpacked
            && !(data.skip_packing_with_no_target && a.no_target)
            && data.pack > 0;
        if pack {
            a.packing = Packing::Packing;
            a.anim_frames = self.pack_frames(data.pack, data.variation);
            true
        } else {
            self.finish_ability(index, a, data);
            false
        }
    }
    /// `SpecialPowerModule::startPowerRecharge` of the ability's own power.
    fn recharge_ability(&mut self, id: u32, power: &str) {
        let Some(slot) = self
            .object(id)
            .and_then(|o| o.special_powers.iter().position(|t| t.power == power))
        else {
            return;
        };
        self.start_power_recharge(id, slot, power);
    }
    /// `isWithinStartAbilityRange` (2D bounding-sphere distance; no LOS or contact test).
    fn within_start_range(&self, index: usize, a: &Ability, data: &AbilityData) -> bool {
        if a.within_range {
            return true;
        }
        self.ability_distance(index, a)
            .is_none_or(|d| d <= data.start_range)
    }
    /// `getDistanceSquared(FROM_BOUNDINGSPHERE_2D)` to the target, None without one.
    fn ability_distance(&self, index: usize, a: &Ability) -> Option<f32> {
        let o = self.objects[index].as_ref().unwrap();
        let radius = |template: usize| {
            let g = self.retained.geometries[template];
            if g.minor > 0.0 {
                g.major.hypot(g.minor)
            } else {
                g.major
            }
        };
        let (at, other) = match (a.target, a.position) {
            (Some(t), _) => match self.object(t) {
                Some(t) => (t.position, radius(t.template)),
                None => return Some(0.0),
            },
            (None, Some(p)) => (p, 0.0),
            (None, None) => return None,
        };
        let d = (o.position[0] - at[0]).hypot(o.position[1] - at[1]) - radius(o.template) - other;
        Some(d.max(0.0))
    }
    /// `startPreparation`.
    fn start_preparation(&mut self, index: usize, a: &mut Ability, data: &AbilityData, kind: Kind) {
        a.prep_frames = data.preparation;
        let o = self.objects[index].as_ref().unwrap();
        let (id, player) = (o.actor.id, o.actor.player);
        let target = a
            .target
            .and_then(|t| self.object(t))
            .map(|t| t.actor.player);
        match kind {
            // A colleague's capture returns before the power is marked triggered.
            Kind::InfantryCapture if target == Some(player) => return,
            Kind::HackerDisable | Kind::LotusCapture | Kind::VehicleHack | Kind::StealCash
                if target == Some(player) =>
            {
                return;
            }
            _ => {}
        }
        // markSpecialPowerTriggered.
        self.recharge_ability(id, &data.power);
        self.command(id, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
            ai.idle(view, id, rng, effects, ctx, false, false, CommandSource::Ai)
        });
    }
    /// `continuePreparation`: false aborts.
    fn continue_preparation(
        &mut self,
        index: usize,
        a: &Ability,
        data: &AbilityData,
        kind: Kind,
    ) -> bool {
        if data.abort_range < HUGE_DISTANCE
            && self
                .ability_distance(index, a)
                .is_some_and(|d| d > data.abort_range)
        {
            return false;
        }
        let o = self.objects[index].as_ref().unwrap();
        let (id, player) = (o.actor.id, o.actor.player);
        match kind {
            Kind::VehicleHack | Kind::InfantryCapture | Kind::LotusCapture => {
                let Some(t) = a.target.and_then(|t| self.object(t)) else {
                    return false;
                };
                if t.actor.player == player {
                    return false;
                }
                if kind == Kind::InfantryCapture {
                    // Infantry capture keeps restarting its recharge while in use.
                    self.recharge_ability(id, &data.power);
                }
            }
            _ => {}
        }
        true
    }
    /// `triggerAbilityEffect`.
    fn trigger_ability(&mut self, index: usize, a: &Ability, data: &AbilityData, kind: Kind) {
        let o = self.objects[index].as_ref().unwrap();
        let (id, player) = (o.actor.id, o.actor.player);
        if data.award_xp != 0 {
            self.add_experience_points(index, data.award_xp);
        }
        let skill = if data.skill_points != -1 {
            data.skill_points
        } else {
            data.award_xp
        };
        if skill > 0 {
            self.add_skill_points_for_kill(player, skill);
        }
        let Some(target) = a.target.filter(|&t| self.object(t).is_some()) else {
            return;
        };
        let t = self.object(target).unwrap();
        let owner = t.actor.player;
        match kind {
            Kind::HackerDisable | Kind::VehicleHack => {
                if owner != player {
                    let until = self.tick + data.effect_duration;
                    let t = self.index(target).unwrap();
                    self.set_hacked_until(t, until);
                }
            }
            Kind::InfantryCapture | Kind::LotusCapture => {
                if owner == player {
                    return;
                }
                if self.garrisonable(target) {
                    // removeAllContained, and a garrisonable building stays put.
                    for rider in self.riders(target) {
                        self.command(
                            rider,
                            CommandSource::Ai,
                            |ai, view, rng, effects, _, ctx| {
                                ai.exit_object(
                                    view,
                                    rider,
                                    rng,
                                    effects,
                                    ctx,
                                    target,
                                    CommandSource::Ai,
                                )
                            },
                        );
                    }
                    return;
                }
                self.capture_object(target, player);
                if kind == Kind::LotusCapture {
                    self.recharge_ability(id, &data.power);
                }
            }
            Kind::StealCash => {
                let Some(c) = self.construction.as_mut() else {
                    return;
                };
                let cash = c
                    .report
                    .players
                    .get(&owner)
                    .map_or(0, |p| p.money.min(1000));
                if cash > 0 && c.report.players.contains_key(&player) {
                    c.report.players.get_mut(&owner).unwrap().money -= cash;
                    let p = c.report.players.get_mut(&player).unwrap();
                    p.money = p.money.wrapping_add(cash);
                }
            }
        }
    }
    /// `finishAbility`: flee from the target, else go idle; then onExit.
    fn finish_ability(&mut self, index: usize, a: &Ability, data: &AbilityData) {
        let o = self.objects[index].as_ref().unwrap();
        let (id, position) = (o.actor.id, o.position);
        let valid = a.target.is_some() || a.position.is_some();
        if data.flee_range > 0.0 && valid {
            let angle = self
                .partition
                .as_ref()
                .and_then(|p| p.entry(id))
                .map_or(0.0, |e| e.angle);
            let sign = if data.flip_after_unpack || data.flip_after_pack {
                1.0
            } else {
                -1.0
            };
            let goal = [
                position[0] + sign * angle.cos() * data.flee_range,
                position[1] + sign * angle.sin() * data.flee_range,
                position[2],
            ];
            self.group_move_to_position(&[id], goal, CommandSource::Ai);
        } else {
            self.command(id, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
                ai.idle(view, id, rng, effects, ctx, false, false, CommandSource::Ai)
            });
        }
        self.exit_ability(index);
    }
    /// `onExit`.
    fn exit_ability(&mut self, index: usize) {
        self.objects[index].as_mut().unwrap().ability = None;
    }
    /// `Object::defect` for a captured structure: its production is refunded, its power
    /// and team follow the new owner, and it looks for them.
    fn capture_object(&mut self, target: u32, player: u32) {
        self.cancel_all_production(target);
        let Some(index) = self.index(target) else {
            return;
        };
        let o = self.objects[index].as_ref().unwrap();
        let (old, template, complete) = (
            o.actor.player,
            o.template,
            !self.under_construction_site(target),
        );
        let team = self
            .players
            .as_ref()
            .and_then(|r| r.player(player).map(|p| p.default_team));
        let teams = self.teams.is_some();
        let o = self.objects[index].as_mut().unwrap();
        o.actor.player = player;
        o.team = team;
        o.team_instance = team.filter(|_| teams).map(|t| t as u32);
        if complete && let Some(c) = self.construction.as_mut() {
            let energy = c.specs[template].energy;
            let mut move_power = |who: u32, sign: i32| {
                if let Some(p) = c.report.players.get_mut(&who) {
                    if energy > 0 {
                        p.production += sign * energy;
                    } else {
                        p.consumption += sign * -energy;
                    }
                }
            };
            move_power(old, -1);
            move_power(player, 1);
        }
        self.handle_shroud(target);
    }
    /// `Object::setDisabledUntil(DISABLED_HACKED)`; the first disabling edge takes a
    /// power plant's production away (`onDisabledEdge`).
    pub(super) fn set_hacked_until(&mut self, index: usize, frame: u32) {
        let now = self.tick;
        let o = self.objects[index].as_mut().unwrap();
        let edge = !o.disabled(now);
        o.hacked_until = frame;
        o.hacked = frame > now;
        if edge && o.hacked {
            self.disabled_power_edge(index, true);
        }
    }
    /// `Object::checkDisabledStatus` for DISABLED_HACKED, at the end of the frame.
    pub(super) fn update_hacked(&mut self) {
        let now = self.tick;
        for index in 0..self.objects.len() {
            let Some(o) = self.objects[index].as_mut() else {
                continue;
            };
            if o.hacked && now >= o.hacked_until {
                o.hacked = false;
                if !o.disabled(now) {
                    self.disabled_power_edge(index, false);
                }
            }
        }
    }
    /// `onDisabledEdge`'s power adjustment: a producer's EnergyProduction (and an
    /// upgraded plant's bonus) leaves while it is disabled.
    fn disabled_power_edge(&mut self, index: usize, disabling: bool) {
        let o = self.objects[index].as_ref().unwrap();
        let (player, template) = (o.actor.player, o.template);
        let upgraded = o.upgraded.iter().any(|&slot| {
            matches!(
                o.modules[slot],
                ModuleData::Upgrade {
                    effect: crate::upgrade::Effect::PowerPlant,
                    ..
                }
            )
        });
        let Some(c) = &mut self.construction else {
            return;
        };
        let spec = &c.specs[template];
        if spec.energy <= 0 {
            return;
        }
        let amount = spec.energy + if upgraded { spec.energy_bonus } else { 0 };
        let Some(p) = c.report.players.get_mut(&player) else {
            return;
        };
        p.production += if disabling { -amount } else { amount };
        let brown_out = p.production < p.consumption;
        self.power_brown_out(player, brown_out);
    }
}
