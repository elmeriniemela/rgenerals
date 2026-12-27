//! `SpecialAbilityUpdate`: a unit walks to its target, unpacks, prepares, triggers the
//! effect (capture, hacks, cash theft, charges), optionally repeats it, then packs up.
//! DISABLED_HACKED and `StickyBombUpdate` live here too. See docs/ATTACK.md#special-abilities.
use super::*;
use crate::pathfinding::CELL_SIZE;
use crate::projectile as proj;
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
    /// SpecialObject (the charge) and its bookkeeping flags.
    pub special_object: String,
    pub max_special_objects: u32,
    pub special_objects_persistent: bool,
    /// AlwaysValidateSpecialObjects: the module stays awake while inactive, so its
    /// count drops charges that are gone; otherwise it sleeps and keeps counting them.
    #[serde(default)]
    pub always_validate: bool,
    pub persist_when_owner_dies: bool,
    pub lose_stealth_on_trigger: bool,
    pub pre_trigger_unstealth: u32,
    pub persistence_requires_recharge: bool,
    /// NeedToFaceTarget and ApproachRequiresLOS (both default on).
    #[serde(default = "yes")]
    pub need_to_face: bool,
    #[serde(default = "yes")]
    pub approach_requires_los: bool,
    /// DoCaptureFX: the target flashes in the capturer's house color.
    #[serde(default)]
    pub do_capture_fx: bool,
    /// PackSound, UnpackSound, PrepSoundLoop and TriggerSound event names.
    #[serde(default)]
    pub pack_sound: String,
    #[serde(default)]
    pub unpack_sound: String,
    #[serde(default)]
    pub prep_sound_loop: String,
    #[serde(default)]
    pub trigger_sound: String,
    /// SpecialObjectAttachToBone: where a laser special object starts.
    #[serde(default)]
    pub attach_bone: String,
}
/// `LaserUpdate::initLaser` from SpecialAbilityUpdate::initLaser on a laser special
/// object (the Missile Defender's LaserBeam, the hackers' BinaryDataStream): it starts
/// at the ability owner's bone (the client follows it) and ends at the target's
/// center as of the last init.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AbilityLaser {
    pub parent: u32,
    pub bone: String,
    pub end: [f32; 3],
}
fn yes() -> bool {
    true
}
/// `StickyBombUpdateModuleData`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct StickyData {
    pub offset_z: f32,
    /// GeometryBasedDamageWeapon: its radii grow by the target's bounding circle.
    pub weapon: Option<String>,
    /// GeometryBasedDamageFX, played at the target with the grown secondary radius.
    #[serde(default)]
    pub fx: Option<String>,
}
/// `GeometryInfo::getBoundingCircleRadius`.
pub(super) fn bounding_circle(g: crate::partition::Geometry) -> f32 {
    match g.shape {
        crate::partition::Shape::Box => rgenerals_compat::numeric::hypot(g.major, g.minor),
        _ => g.major,
    }
}
/// `BOOBY_TRAP_SCAN_RANGE`.
const BOOBY_TRAP_SCAN_RANGE: f32 = 25.0;
/// SPECIAL_ABILITY_HUGE_DISTANCE.
const HUGE_DISTANCE: f32 = 10_000_000.0;
/// `SpecialAbilityUpdate::PackingState`.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Packing {
    None,
    Packed,
    Unpacking,
    Unpacked,
    Packing,
}
/// An active SpecialAbilityUpdate (`m_active`) and its module slot; each module runs
/// on its own.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Ability {
    pub slot: usize,
    pub target: Option<u32>,
    pub position: Option<[f32; 3]>,
    pub prep_frames: u32,
    pub anim_frames: u32,
    pub packing: Packing,
    pub within_range: bool,
    pub no_target: bool,
    /// `m_facingInitiated` and `m_facingComplete`.
    pub facing_initiated: bool,
    pub facing_complete: bool,
    /// OBJECT_STATUS_IS_USING_ABILITY: set once the preparation starts.
    pub using: bool,
    /// The model condition flags the update sets.
    pub conditions: AbilityConditions,
    /// `setAnimationCompletionTime`: the frame it was called and its frame count.
    pub completion: Option<(u32, u32)>,
    /// `m_captureFlashPhase`.
    pub flash_phase: f32,
}
/// UNPACKING, PACKING, FIRING_A and RAISING_FLAG as SpecialAbilityUpdate sets them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AbilityConditions {
    pub unpacking: bool,
    pub packing: bool,
    pub firing_a: bool,
    pub raising_flag: bool,
}
/// The SpecialPowerTypes this update ports.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    InfantryCapture,
    LotusCapture,
    HackerDisable,
    VehicleHack,
    StealCash,
    Tnt,
    TimedCharges,
    RemoteCharges,
    BoobyTrap,
    LaserMissiles,
    HelixNapalm,
    Disguise,
}
fn kind_of(name: &str) -> Option<Kind> {
    Some(match name {
        "SPECIAL_INFANTRY_CAPTURE_BUILDING" => Kind::InfantryCapture,
        "SPECIAL_BLACKLOTUS_CAPTURE_BUILDING" => Kind::LotusCapture,
        "SPECIAL_HACKER_DISABLE_BUILDING" => Kind::HackerDisable,
        "SPECIAL_BLACKLOTUS_DISABLE_VEHICLE_HACK" => Kind::VehicleHack,
        "SPECIAL_BLACKLOTUS_STEAL_CASH_HACK" => Kind::StealCash,
        "SPECIAL_TANKHUNTER_TNT_ATTACK" => Kind::Tnt,
        "SPECIAL_TIMED_CHARGES" => Kind::TimedCharges,
        "SPECIAL_REMOTE_CHARGES" => Kind::RemoteCharges,
        "SPECIAL_BOOBY_TRAP" => Kind::BoobyTrap,
        "SPECIAL_MISSILE_DEFENDER_LASER_GUIDED_MISSILES" => Kind::LaserMissiles,
        "SPECIAL_HELIX_NAPALM_BOMB" => Kind::HelixNapalm,
        "SPECIAL_DISGUISE_AS_VEHICLE" => Kind::Disguise,
        _ => return None,
    })
}
impl World {
    pub(super) fn power_kind(&self, power: &str) -> &str {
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
    /// `evaluateContextCommand`'s special-ability clicks after attacking: building
    /// capture, vehicle hacking, cash stealing and building disabling, in that order.
    /// The first kind a selected unit could use now on `target` (ready, not shrouded,
    /// `ActionManager`'s test) picks the power of that kind from the first selected
    /// unit; none if it lacks one.
    pub fn context_ability(&self, members: &[u32], target: u32) -> Option<String> {
        let groups: [&[Kind]; 4] = [
            &[Kind::InfantryCapture, Kind::LotusCapture],
            &[Kind::VehicleHack],
            &[Kind::StealCash],
            &[Kind::HackerDisable],
        ];
        self.object(target)?;
        let powers_of = |id: u32, kinds: &[Kind]| -> Vec<String> {
            self.object(id).map_or(vec![], |o| {
                o.modules
                    .iter()
                    .filter_map(|m| match m {
                        ModuleData::SpecialAbility { data, .. }
                            if kind_of(self.power_kind(&data.power))
                                .is_some_and(|k| kinds.contains(&k)) =>
                        {
                            Some(data.power.clone())
                        }
                        _ => None,
                    })
                    .collect()
            })
        };
        for kinds in groups {
            let able = members.iter().any(|&m| {
                !self.shrouded_for_action(m, target, CommandSource::Player)
                    && powers_of(m, kinds).iter().any(|power| {
                        self.special_power_status(m, power).is_some_and(|s| s.0)
                            && if kinds == [Kind::HackerDisable] {
                                self.can_disable_building_via_hacking(m, target)
                            } else {
                                self.can_do_ability_at(m, power, target)
                            }
                    })
            });
            if able {
                return powers_of(*members.first()?, kinds).into_iter().next();
            }
        }
        None
    }
    /// Whether a context ability is SPECIAL_INFANTRY_CAPTURE_BUILDING, whose hint is
    /// MSG_CAPTUREBUILDING_HINT; the Black Lotus's and the hacks' are MSG_HACK_HINT.
    pub fn infantry_capture(&self, power: &str) -> bool {
        kind_of(self.power_kind(power)) == Some(Kind::InfantryCapture)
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
        let r = self.object_relationship(o, t);
        let enemies = r == crate::players::Relationship::Enemies;
        let allies = r == crate::players::Relationship::Allies;
        // STEALTHED, not DETECTED, not DISGUISED.
        let hidden = self.stealthed_undetected(target) && t.disguised.is_none();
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
                    && !(self.garrisonable(target) && {
                        let (count, stealth) = self.stealth_garrison_counts(target);
                        count > stealth
                    })
                    && !self.appears_to_contain_friendlies(t, o)
            }
            // canDisableVehicleViaHacking.
            Some(Kind::VehicleHack) => {
                !kind("AIRCRAFT")
                    && !self.airborne_target(target)
                    && enemies
                    && kind("VEHICLE")
                    && !hidden
                    && !self.appears_to_contain_friendlies(t, o)
            }
            // canStealCashViaHacking.
            Some(Kind::StealCash) => {
                !constructing
                    && enemies
                    && kind("CASH_GENERATOR")
                    && kind("CAPTURABLE")
                    && !kind("REBUILD_HOLE")
                    && !hidden
                    && !self.appears_to_contain_friendlies(t, o)
            }
            Some(Kind::Tnt) => kind("STRUCTURE") || (kind("VEHICLE") && !kind("AIRCRAFT")),
            Some(Kind::BoobyTrap) => kind("STRUCTURE") && !enemies,
            Some(Kind::LaserMissiles) => kind("VEHICLE") && enemies,
            Some(Kind::Disguise) => {
                kind("VEHICLE") && !kind("AIRCRAFT") && !kind("BOAT") && !kind("CLIFF_JUMPER")
            }
            Some(kind_ @ (Kind::TimedCharges | Kind::RemoteCharges | Kind::HelixNapalm)) => {
                if kind("BRIDGE") || kind("BRIDGE_TOWER") || !(kind("STRUCTURE") || kind("VEHICLE"))
                {
                    return false;
                }
                let Some(slot) = self.ability_slot(id, power) else {
                    return false;
                };
                let ModuleData::SpecialAbility { data, .. } = &o.modules[slot] else {
                    return false;
                };
                // Room for another charge, none of ours on it, nor the other kind's.
                let other = if kind_ == Kind::RemoteCharges {
                    "SPECIAL_TIMED_CHARGES"
                } else {
                    "SPECIAL_REMOTE_CHARGES"
                };
                let other_slot = o.modules.iter().position(|m| {
                    matches!(m, ModuleData::SpecialAbility { data, .. } if self.power_kind(&data.power) == other)
                });
                (self.special_objects(id, slot).len() as u32) < data.max_special_objects
                    && !self.charge_on(id, slot, target)
                    && !other_slot.is_some_and(|s| self.charge_on(id, s, target))
            }
            None => false,
        }
    }
    /// `ActionManager::canDisableBuildingViaHacking`, the Hacker's context click (the
    /// source's readiness and shroud are checked by the caller): an enemy structure
    /// that is capturable (or a tech building not IMMUNE_TO_CAPTURE), finished, not a
    /// rebuild hole, seen through stealth and not apparently friendly.
    fn can_disable_building_via_hacking(&self, id: u32, target: u32) -> bool {
        let (Some(o), Some(t)) = (self.object(id), self.object(target)) else {
            return false;
        };
        let kind = |k: &str| self.templates[t.template].is_kind_of(k);
        !Self::effectively_dead(t)
            && self.hostile(o, t)
            && kind("STRUCTURE")
            && (kind("CAPTURABLE") || (kind("FS_TECHNOLOGY") && !kind("IMMUNE_TO_CAPTURE")))
            && !kind("REBUILD_HOLE")
            && !self.under_construction(target)
            && !(self.stealthed_undetected(target) && t.disguised.is_none())
            && !self.appears_to_contain_friendlies(t, o)
    }
    /// `m_specialObjectIDList` as the module last validated it: an awake module (active,
    /// or AlwaysValidateSpecialObjects) drops the missing ones every frame; a sleeping one
    /// still counts the charges gone since its last update (`calcSleepTime`).
    fn special_objects(&self, id: u32, slot: usize) -> Vec<u32> {
        let Some(o) = self.object(id) else {
            return vec![];
        };
        let awake = o.abilities.iter().any(|a| a.slot == slot)
            || matches!(&o.modules[slot], ModuleData::SpecialAbility { data, .. } if data.always_validate);
        o.special_objects.get(&slot).map_or(vec![], |list| {
            list.iter()
                .copied()
                .filter(|&s| !awake || self.object(s).is_some())
                .collect()
        })
    }
    /// `validateSpecialObjects`, at the start of each update of an active module.
    fn validate_special_objects(&mut self, index: usize, slot: usize) {
        let o = self.objects[index].as_ref().unwrap();
        let Some(list) = o.special_objects.get(&slot) else {
            return;
        };
        let list: Vec<u32> = list
            .iter()
            .copied()
            .filter(|&s| self.object(s).is_some())
            .collect();
        self.objects[index]
            .as_mut()
            .unwrap()
            .special_objects
            .insert(slot, list);
    }
    /// `findSpecialObjectWithProducerID`: a charge of this module rides `target`.
    fn charge_on(&self, id: u32, slot: usize, target: u32) -> bool {
        self.special_objects(id, slot)
            .iter()
            .any(|&s| self.object(s).is_some_and(|c| c.producer == target))
    }
    fn airborne_target(&self, id: u32) -> bool {
        self.object(id).is_some_and(|o| o.airborne_target)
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
        let o = self.objects[index].as_mut().unwrap();
        o.abilities.retain(|a| a.slot != slot);
        o.abilities.push(Ability {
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
            facing_initiated: false,
            facing_complete: false,
            using: false,
            conditions: AbilityConditions::default(),
            completion: None,
            flash_phase: 0.0,
        });
        o.abilities.sort_by_key(|a| a.slot);
        // Mutually exclusive specials stop (onExit) when another one starts.
        let others: Vec<usize> = o
            .abilities
            .iter()
            .map(|a| a.slot)
            .filter(|&s| s != slot)
            .collect();
        for other in others {
            let ModuleData::SpecialAbility { data, .. } =
                &self.objects[index].as_ref().unwrap().modules[other]
            else {
                continue;
            };
            let exclusive = matches!(
                self.power_kind(&data.power),
                "SPECIAL_BLACKLOTUS_DISABLE_VEHICLE_HACK"
                    | "SPECIAL_BLACKLOTUS_STEAL_CASH_HACK"
                    | "SPECIAL_BLACKLOTUS_CAPTURE_BUILDING"
                    | "SPECIAL_REMOTE_CHARGES"
                    | "SPECIAL_TIMED_CHARGES"
                    | "SPECIAL_INFANTRY_CAPTURE_BUILDING"
                    | "SPECIAL_BOOBY_TRAP"
            );
            if exclusive {
                self.exit_ability(index, other, false);
            }
        }
    }
    /// The model conditions an active ability sets, and its latest
    /// `setAnimationCompletionTime` (frame, frames), for the client.
    pub fn ability_conditions(&self, id: u32) -> Option<(AbilityConditions, Option<(u32, u32)>)> {
        let abilities = &self.object(id)?.abilities;
        let mut c = AbilityConditions::default();
        for a in abilities {
            c.unpacking |= a.conditions.unpacking;
            c.packing |= a.conditions.packing;
            c.firing_a |= a.conditions.firing_a;
            c.raising_flag |= a.conditions.raising_flag;
        }
        let completion = abilities.iter().filter_map(|a| a.completion).max();
        (!abilities.is_empty()).then_some((c, completion))
    }
    /// `findSpecialAbilityUpdate(SPECIAL_TANKHUNTER_TNT_ATTACK)->isActive()`.
    pub(super) fn placing_tnt(&self, o: &Object) -> bool {
        o.abilities.iter().any(|a| {
            matches!(&o.modules[a.slot], ModuleData::SpecialAbility { data, .. }
                if kind_of(self.power_kind(&data.power)) == Some(Kind::Tnt))
        })
    }
    /// OBJECT_STATUS_IS_USING_ABILITY.
    pub(super) fn using_ability_status(o: &Object) -> bool {
        o.abilities.iter().any(|a| a.using)
    }
    /// The started abilities, once a frame.
    pub(super) fn update_special_abilities(&mut self) {
        let now = self.tick;
        let active: Vec<(usize, usize)> = (0..self.objects.len())
            .filter_map(|i| self.objects[i].as_ref().map(|o| (i, o)))
            .filter(|(_, o)| !o.disabled(now))
            .flat_map(|(i, o)| o.abilities.iter().map(move |a| (i, a.slot)))
            .collect();
        for (index, slot) in active {
            self.update_special_ability(index, slot);
        }
    }
    /// `SpecialAbilityUpdate::update` of the module in `slot`.
    fn update_special_ability(&mut self, index: usize, slot: usize) {
        let Some(o) = self.objects[index].as_ref() else {
            return;
        };
        let Some(mut a) = o.abilities.iter().find(|a| a.slot == slot).copied() else {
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
        self.validate_special_objects(index, slot);
        let o = self.objects[index].as_ref().unwrap();
        if Self::effectively_dead(o) {
            self.exit_ability(index, slot, true);
            return;
        }
        if o.ai
            .as_ref()
            .is_none_or(|ai| ai.last_source() != Some(CommandSource::Ai))
        {
            self.exit_ability(index, slot, false);
            return;
        }
        // Moving breaks a capture as a direct order would (but not the facing turn).
        if o.ai.as_ref().is_some_and(Ai::is_moving)
            && a.packing != Packing::None
            && a.within_range
            && !a.facing_initiated
            && matches!(kind, Kind::InfantryCapture | Kind::LotusCapture)
        {
            self.exit_ability(index, slot, false);
            return;
        }
        // handlePackingProcessing.
        if a.anim_frames > 0 {
            a.anim_frames -= 1;
            if a.anim_frames > 0 {
                // PreTriggerUnstealthTime: the unit shows itself before triggering.
                if data.lose_stealth_on_trigger && a.anim_frames < data.pre_trigger_unstealth {
                    self.mark_detected(index);
                }
                self.store_ability(index, a);
                return;
            }
            a.conditions.unpacking = false;
            a.conditions.packing = false;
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
                    Kind::StealCash | Kind::BoobyTrap => hidden && a.prep_frames != 0,
                    Kind::TimedCharges | Kind::RemoteCharges => {
                        let unpack = a.packing == Packing::Packed
                            && !(data.skip_packing_with_no_target && a.no_target)
                            && data.unpack > 0;
                        !unpack && hidden && a.prep_frames != 0
                    }
                    Kind::VehicleHack => hidden,
                    Kind::LaserMissiles => {
                        self.templates[t.template].is_kind_of("STRUCTURE") || hidden
                    }
                    Kind::Tnt | Kind::HelixNapalm | Kind::Disguise => false,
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
            self.exit_ability(index, slot, false);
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
                } else if !self.end_ability(index, &mut a, &data, kind, true) {
                    return;
                }
            } else if !self.continue_preparation(index, &mut a, &data, kind)
                && !self.end_ability(index, &mut a, &data, kind, false)
            {
                return;
            }
        } else if self.within_start_range(index, &a, &data) {
            a.within_range = true;
            // isFacing: an initiated turn completes once the AI is idle again; while it
            // is still turning the ability goes on (unpacking cuts the turn short).
            let idle = self.objects[index]
                .as_ref()
                .unwrap()
                .ai
                .as_ref()
                .is_some_and(Ai::is_idle);
            let facing = a.facing_initiated && !a.facing_complete && !idle;
            if a.facing_initiated && !a.facing_complete && idle {
                a.facing_complete = true;
            }
            if !facing && data.need_to_face && !(a.facing_initiated && a.facing_complete) {
                self.start_facing(index, &mut a);
                self.store_ability(index, a);
                return;
            }
            if a.packing == Packing::Packed
                && !(data.skip_packing_with_no_target && a.no_target)
                && data.unpack > 0
            {
                // startUnpacking.
                a.packing = Packing::Unpacking;
                a.anim_frames = self.pack_frames(data.unpack, data.variation);
                a.conditions.packing = false;
                a.conditions.unpacking = true;
                self.ability_sound(id, &data.unpack_sound);
                a.completion = Some((self.tick, a.anim_frames));
                self.ability_busy(id);
            } else if a.packing == Packing::Unpacked {
                self.start_preparation(index, &mut a, &data, kind);
                if a.prep_frames == 0 {
                    self.trigger_ability(index, &a, &data, kind);
                    if persistent_recharge {
                        a.prep_frames = data.persistent;
                        self.recharge_ability(id, &data.power);
                    } else if !self.end_ability(index, &mut a, &data, kind, true) {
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
            self.approach_target(index, &a);
        }
        self.store_ability(index, a);
    }
    /// `approachTarget`: ignoreObstacle(target) then aiMoveToObject, or aiMoveToPosition.
    fn approach_target(&mut self, index: usize, a: &Ability) {
        let o = self.objects[index].as_mut().unwrap();
        let id = o.actor.id;
        match (a.target, a.position) {
            (Some(t), _) => {
                if self.object(t).is_none() {
                    return;
                }
                if let Some(ai) = self.objects[index].as_mut().unwrap().ai.as_mut() {
                    ai.ignore_obstacle(t);
                }
                self.command(id, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
                    ai.move_to_object(view, id, rng, effects, ctx, t, CommandSource::Ai)
                });
            }
            (None, Some(p)) => self.ability_move_to(index, p),
            (None, None) => {}
        }
    }
    /// `aiMoveToPosition(CMD_FROM_AI)`: a busy unit takes it as a temporary move.
    fn ability_move_to(&mut self, index: usize, goal: [f32; 3]) {
        let o = self.objects[index].as_ref().unwrap();
        let id = o.actor.id;
        let mobile = self.is_mobile(o);
        self.command(id, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
            ai.move_to_position(
                view,
                id,
                rng,
                effects,
                ctx,
                goal,
                mobile,
                false,
                CommandSource::Ai,
            )
        });
    }
    fn store_ability(&mut self, index: usize, a: Ability) {
        if let Some(stored) = self.objects[index]
            .as_mut()
            .and_then(|o| o.abilities.iter_mut().find(|s| s.slot == a.slot))
        {
            *stored = a;
        }
    }
    /// `startFacing`: idle, reset the dynamic physics, then face the target or spot.
    fn start_facing(&mut self, index: usize, a: &mut Ability) {
        let id = self.objects[index].as_ref().unwrap().actor.id;
        self.command(id, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
            ai.idle(view, id, rng, effects, ctx, false, false, CommandSource::Ai)
        });
        if let Some((_, physics)) = self.physics.get_mut(&id) {
            physics.reset_dynamic_physics();
        }
        a.facing_initiated = true;
        let target = match (a.target.filter(|&t| self.object(t).is_some()), a.position) {
            (Some(t), _) => Ok(t),
            (None, Some(p)) => Err(p),
            (None, None) => return,
        };
        self.command(id, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
            ai.face(view, id, rng, effects, ctx, target, CommandSource::Ai)
        });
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
    fn end_ability(
        &mut self,
        index: usize,
        a: &mut Ability,
        data: &AbilityData,
        kind: Kind,
        success: bool,
    ) -> bool {
        let id = self.objects[index].as_ref().unwrap().actor.id;
        self.prep_loop(id, data, false);
        // endPreparation: the lasers (and a capture's objects) go with the preparation.
        if matches!(
            kind,
            Kind::LaserMissiles
                | Kind::HackerDisable
                | Kind::VehicleHack
                | Kind::LotusCapture
                | Kind::StealCash
                | Kind::InfantryCapture
        ) {
            self.kill_special_objects(index, a.slot);
        }
        let pack = a.packing == Packing::Unpacked
            && !(data.skip_packing_with_no_target && a.no_target)
            && data.pack > 0;
        if pack {
            // startPacking.
            a.packing = Packing::Packing;
            a.anim_frames = self.pack_frames(data.pack, data.variation);
            a.conditions.unpacking = false;
            a.conditions.raising_flag = false;
            a.conditions.packing = true;
            self.ability_sound(id, &data.pack_sound);
            a.completion = Some((self.tick, a.anim_frames));
            self.ability_busy(id);
            if success {
                let voice = match kind {
                    Kind::LotusCapture => SoundSource::PerUnit("VoiceCaptureBuildingComplete"),
                    Kind::VehicleHack => SoundSource::PerUnit("VoiceDisableVehicleComplete"),
                    Kind::StealCash => SoundSource::PerUnit("VoiceStealCashComplete"),
                    _ => SoundSource::Field("VoiceTaskComplete"),
                };
                self.sound(id, voice, None, None);
            }
            true
        } else {
            self.finish_ability(index, a, data);
            false
        }
    }
    /// startPacking/startUnpacking's `aiBusy(CMD_FROM_AI)`.
    fn ability_busy(&mut self, id: u32) {
        self.command(id, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
            ai.busy(view, id, rng, effects, ctx)
        });
    }
    /// A module sound played at the object (an unset one plays nothing).
    fn ability_sound(&mut self, id: u32, name: &str) {
        if !name.is_empty() {
            self.sound(id, SoundSource::Named(name.to_owned()), None, None);
        }
    }
    /// PrepSoundLoop's `addAudioEvent` or `removeAudioEvent`.
    fn prep_loop(&mut self, id: u32, data: &AbilityData, on: bool) {
        if !data.prep_sound_loop.is_empty() {
            let source = SoundSource::Named(data.prep_sound_loop.clone());
            self.sound_loop(id, source, on);
        }
    }
    /// `markSpecialPowerTriggered(NULL)` of the ability's own power: no view object.
    fn recharge_ability(&mut self, id: u32, power: &str) {
        let Some(slot) = self
            .object(id)
            .and_then(|o| o.special_powers.iter().position(|t| t.power == power))
        else {
            return;
        };
        self.trigger_special_power(id, slot, power, None);
    }
    /// `isWithinStartAbilityRange`: within StartAbilityRange (2D bounding spheres), and
    /// for a range under a quarter cell colliding with the target, else (with
    /// ApproachRequiresLOS) the target in line of sight within that undersized range.
    fn within_start_range(&self, index: usize, a: &Ability, data: &AbilityData) -> bool {
        if a.within_range {
            return true;
        }
        let Some(d) = self.ability_distance(index, a) else {
            return true; // No target: this step is useless.
        };
        if d > data.start_range {
            return false;
        }
        let range = (data.start_range - CELL_SIZE * 0.25).max(0.0);
        let id = self.objects[index].as_ref().unwrap().actor.id;
        let target = a.target.filter(|&t| self.object(t).is_some());
        if range == 0.0 && a.target.is_some() {
            return target.is_some_and(|t| self.would_collide(id, t));
        }
        if data.approach_requires_los {
            // iterateObjectsInRange(range) with PartitionFilterLineOfSight finds the
            // target object (a position target is never found).
            return target.is_some_and(|t| d <= range && self.line_of_sight_filter(id, t));
        }
        true
    }
    /// `isWithinAbilityAbortRange`: within AbilityAbortRange, and still colliding with the
    /// target when StartAbilityRange is under a quarter cell.
    fn within_abort_range(&self, index: usize, a: &Ability, data: &AbilityData) -> bool {
        let Some(d) = self.ability_distance(index, a) else {
            return true;
        };
        if d > data.abort_range {
            return false;
        }
        let range = (data.start_range - CELL_SIZE * 0.25).max(0.0);
        if range == 0.0 && a.target.is_some() {
            let id = self.objects[index].as_ref().unwrap().actor.id;
            return a
                .target
                .filter(|&t| self.object(t).is_some())
                .is_some_and(|t| self.would_collide(id, t));
        }
        true
    }
    /// `SpecialAbilityUpdate::isPowerCurrentlyInUse(command)` of the object's first module
    /// of the button's power type: the remote charges' detonate button (no
    /// CONTEXTMODE_COMMAND) without charges, or an ability within range of its target
    /// (a zero-reload power stays usable while packed or packing).
    pub(super) fn power_in_use(&self, id: u32, power: &str, context_command: bool) -> bool {
        let Some(o) = self.object(id) else {
            return false;
        };
        let kind = self.power_kind(power);
        let Some(slot) = o.modules.iter().position(|m| {
            matches!(m, ModuleData::SpecialAbility { data, .. } if self.power_kind(&data.power) == kind)
        }) else {
            return false;
        };
        if kind == "SPECIAL_REMOTE_CHARGES" && !context_command {
            return self.special_objects(id, slot).is_empty();
        }
        let Some(a) = o.abilities.iter().find(|a| a.slot == slot) else {
            return false;
        };
        let reload = self
            .retained
            .special_powers
            .get(power)
            .map_or(1, |p| p.reload);
        if matches!(a.packing, Packing::Packing | Packing::Packed) && reload == 0 {
            return false;
        }
        a.packing != Packing::None && a.within_range
    }
    /// `iteratePotentialCollisions(position, geometry, 0)` finds `other`.
    fn would_collide(&self, id: u32, other: u32) -> bool {
        let (Some(mut this), Some(that)) = (self.collider(id), self.collider(other)) else {
            return false;
        };
        this.angle = 0.0;
        proj::collides(&this, &that) == Some(true)
    }
    /// `PartitionFilterLineOfSight`: clear terrain between the tops of both geometries and
    /// no obstacle blocking the view of a target on the ground.
    pub(super) fn line_of_sight_filter(&self, id: u32, other: u32) -> bool {
        let (Some(o), Some(t)) = (self.object(id), self.object(other)) else {
            return false;
        };
        let top = |template: usize| self.attack_geometry.get(template).map_or(0.0, |g| g.0);
        let from = [
            o.position[0],
            o.position[1],
            o.position[2] + top(o.template),
        ];
        let to = [
            t.position[0],
            t.position[1],
            t.position[2] + top(t.template),
        ];
        let terrain_clear = self
            .terrain
            .as_ref()
            .is_none_or(|terrain| terrain.clear_line_of_sight(from, to).unwrap_or(true));
        if !terrain_clear {
            return false;
        }
        if self.significantly_above_terrain(t) {
            return true;
        }
        let finder = self.pathfinder.as_ref();
        !self.attack_target(id, other).is_some_and(|mut q| {
            q.query.line_of_sight = self.attack_geometry.get(o.template).is_some_and(|g| g.2);
            finder.is_some_and(|f| f.attack_view_blocked(&q.query, o.position))
        })
    }
    /// `getDistanceSquared(FROM_BOUNDINGSPHERE_2D)` to the target, None without one.
    fn ability_distance(&self, index: usize, a: &Ability) -> Option<f32> {
        let o = self.objects[index].as_ref().unwrap();
        let radius = |template: usize| {
            let g = self.retained.geometries[template];
            if g.minor > 0.0 {
                rgenerals_compat::numeric::hypot(g.major, g.minor)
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
        let d = rgenerals_compat::numeric::hypot(o.position[0] - at[0], o.position[1] - at[1])
            - radius(o.template)
            - other;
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
        if kind == Kind::InfantryCapture
            && let Some(t) = a.target.filter(|_| target.is_some_and(|p| p != player))
            && self.check_and_detonate_booby_trap(t, Some(id))
            && self.dead_id(t)
        {
            return;
        }
        match kind {
            Kind::LaserMissiles => {
                if let Some(t) = a.target.filter(|_| target.is_some()) {
                    self.create_ability_laser(index, a.slot, data, t);
                }
            }
            // A colleague's capture returns before the power is marked triggered.
            Kind::InfantryCapture if target == Some(player) => return,
            Kind::InfantryCapture => {
                a.conditions.unpacking = false;
                a.conditions.raising_flag = true;
                a.completion = Some((self.tick, data.preparation));
                // EVA BuildingBeingStolen and tryInfiltrationEvent warn the victim.
                if let (Some(t), Some(victim)) = (a.target, target) {
                    self.notices.push(Notice::Eva {
                        player: victim,
                        message: "BuildingBeingStolen",
                    });
                    self.infiltration(t);
                }
            }
            Kind::HackerDisable | Kind::LotusCapture | Kind::VehicleHack | Kind::StealCash
                if target == Some(player) =>
            {
                return;
            }
            Kind::HackerDisable | Kind::LotusCapture | Kind::VehicleHack | Kind::StealCash => {
                if let (Some(t), Some(victim)) = (a.target, target) {
                    // The laser's special object sets up the typing animation.
                    if self.create_ability_laser(index, a.slot, data, t) {
                        a.conditions.unpacking = false;
                        a.conditions.firing_a = true;
                    }
                    if kind == Kind::LotusCapture {
                        self.notices.push(Notice::Eva {
                            player: victim,
                            message: "BuildingBeingStolen",
                        });
                    }
                    self.infiltration(t);
                }
            }
            _ => {}
        }
        // markSpecialPowerTriggered.
        self.recharge_ability(id, &data.power);
        self.command(id, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
            ai.idle(view, id, rng, effects, ctx, false, false, CommandSource::Ai)
        });
        a.using = true;
        self.prep_loop(id, data, true);
    }
    /// `continuePreparation`: false aborts.
    fn continue_preparation(
        &mut self,
        index: usize,
        a: &mut Ability,
        data: &AbilityData,
        kind: Kind,
    ) -> bool {
        if data.abort_range < HUGE_DISTANCE && !self.within_abort_range(index, a, data) {
            return false;
        }
        let o = self.objects[index].as_ref().unwrap();
        let (id, player) = (o.actor.id, o.actor.player);
        match kind {
            Kind::VehicleHack
            | Kind::InfantryCapture
            | Kind::LotusCapture
            | Kind::LaserMissiles => {
                let Some(t) = a.target.and_then(|t| self.object(t)) else {
                    return false;
                };
                if t.actor.player == player {
                    return false;
                }
                let target = t.actor.id;
                // The laser follows a moving target.
                if matches!(kind, Kind::LaserMissiles | Kind::VehicleHack) {
                    let end = self.center_position(t);
                    for s in self.special_objects(id, a.slot) {
                        if let Some(l) = self
                            .index(s)
                            .and_then(|i| self.objects[i].as_mut().unwrap().ability_laser.as_mut())
                        {
                            l.end = end;
                        }
                    }
                }
                if data.do_capture_fx && matches!(kind, Kind::InfantryCapture | Kind::LotusCapture)
                {
                    // An odd-to-even phase flashes the target in the capturer's color
                    // and ticks the defector timer.
                    let last = (a.flash_phase as i32) & 1;
                    let increment = 1.0 - a.prep_frames as f32 / data.preparation.max(1) as f32;
                    a.flash_phase += increment / 3.0;
                    if last != 0 && (a.flash_phase as i32) & 1 == 0 {
                        self.notices.push(Notice::CaptureFlash {
                            target,
                            player: Some(player),
                        });
                        let tick = SoundSource::Misc("DefectorTimerTickSound");
                        self.sound(target, tick, None, None);
                    }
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
            self.add_experience_points(index, data.award_xp, true);
        }
        let skill = if data.skill_points != -1 {
            data.skill_points
        } else {
            data.award_xp
        };
        if skill > 0 {
            self.add_skill_points_for_kill(player, skill);
        }
        self.ability_sound(id, &data.trigger_sound);
        if kind == Kind::HelixNapalm {
            // The special object is the bomb: it falls from the helicopter.
            self.create_special_object(index, a.slot, data);
            return;
        }
        if kind == Kind::RemoteCharges && a.target.is_none() && a.position.is_none() {
            // No target: detonate every planted charge (they keep the unit hidden).
            for charge in self.special_objects(id, a.slot) {
                self.detonate_sticky_bomb(charge);
            }
            return;
        }
        let Some(target) = a.target.filter(|&t| self.object(t).is_some()) else {
            return;
        };
        if matches!(
            kind,
            Kind::InfantryCapture
                | Kind::LotusCapture
                | Kind::Tnt
                | Kind::TimedCharges
                | Kind::RemoteCharges
                | Kind::BoobyTrap
        ) && self.check_and_detonate_booby_trap(target, Some(id))
            && (self.dead_id(target) || self.dead_id(id))
        {
            return;
        }
        if data.lose_stealth_on_trigger {
            self.mark_detected(index);
        }
        let t = self.object(target).unwrap();
        let owner = t.actor.player;
        if kind == Kind::BoobyTrap && t.booby_trapped {
            return;
        }
        match kind {
            Kind::HelixNapalm => {}
            Kind::Disguise => self.disguise_as(index, target),
            Kind::Tnt | Kind::TimedCharges | Kind::RemoteCharges | Kind::BoobyTrap => {
                if let Some(charge) = self.create_special_object(index, a.slot, data) {
                    self.init_sticky_bomb(charge, target, Some(id), None);
                }
            }
            Kind::LaserMissiles => {
                // The secondary weapon stays locked while the AI attacks the target.
                let has_secondary = self.objects[index]
                    .as_ref()
                    .unwrap()
                    .weapons(&self.templates)
                    .is_some_and(|d| d.slot(1).is_some());
                if has_secondary {
                    self.set_weapon_lock(index, 1, false);
                    self.command(id, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
                        ai.attack_object(
                            view,
                            id,
                            rng,
                            effects,
                            ctx,
                            target,
                            false,
                            false,
                            CommandSource::Ai,
                        )
                    });
                }
            }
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
                // The local victim hears EVA BuildingStolen.
                self.notices.push(Notice::Eva {
                    player: owner,
                    message: "BuildingStolen",
                });
                // defect(team, 1): one frame of flash.
                self.defect(target, player, 1);
                self.academy_capture(player);
                if kind == Kind::LotusCapture {
                    self.recharge_ability(id, &data.power);
                }
            }
            // Steals a thousand (or the rest), counted as earned, with the cash
            // texts at both ends and EVA_CashStolen for the victim.
            Kind::StealCash => {
                if self.steal_cash(id, target, 1000) > 0 {
                    self.notices.push(Notice::Eva {
                        player: owner,
                        message: "CashStolen",
                    });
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
            let mut goal = [
                position[0] + sign * rgenerals_compat::numeric::cos(angle) * data.flee_range,
                position[1] + sign * rgenerals_compat::numeric::sin(angle) * data.flee_range,
                position[2],
            ];
            // Not back toward one of our own mines (a charge just planted): from the
            // closest one within the flee range of the goal (FROM_CENTER_2D), flee
            // that range directly away from it instead.
            let player = o.actor.player;
            let mine = self.partition.as_ref().and_then(|p| {
                p.closest(
                    id,
                    goal,
                    data.flee_range,
                    |other| {
                        let m = self.object(other)?;
                        let (dx, dy) = (m.position[0] - goal[0], m.position[1] - goal[1]);
                        Some(dx * dx + dy * dy)
                    },
                    |other| {
                        self.object(other).is_some_and(|m| {
                            m.actor.player == player
                                && self.templates[m.template].is_kind_of("MINE")
                        })
                    },
                )
            });
            if let Some(m) = mine.and_then(|m| self.object(m)) {
                let (dx, dy) = (goal[0] - m.position[0], goal[1] - m.position[1]);
                let length = rgenerals_compat::numeric::hypot(dx, dy);
                let (nx, ny) = if length > 0.0 {
                    (dx / length, dy / length)
                } else {
                    (0.0, 0.0)
                };
                goal = [
                    m.position[0] + nx * data.flee_range,
                    m.position[1] + ny * data.flee_range,
                    m.position[2],
                ];
            }
            // aiMoveToPosition, then ignoreObstacle(target).
            self.ability_move_to(index, goal);
            if let Some(t) = a.target.filter(|&t| self.object(t).is_some())
                && let Some(ai) = self.objects[index].as_mut().unwrap().ai.as_mut()
            {
                ai.ignore_obstacle(t);
            }
        } else {
            self.command(id, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
                ai.idle(view, id, rng, effects, ctx, false, false, CommandSource::Ai)
            });
        }
        self.exit_ability(index, a.slot, false);
    }
    /// `onExit`: non-persistent special objects go (persistent ones too when the owner
    /// dies, unless they outlive it).
    fn exit_ability(&mut self, index: usize, slot: usize, cleanup: bool) {
        let o = self.objects[index].as_mut().unwrap();
        let Some(at) = o.abilities.iter().position(|a| a.slot == slot) else {
            return;
        };
        let a = o.abilities.remove(at);
        let ModuleData::SpecialAbility { data, .. } = &o.modules[a.slot] else {
            return;
        };
        let data = data.clone();
        let id = o.actor.id;
        self.prep_loop(id, &data, false);
        if !data.special_objects_persistent || cleanup && !data.persist_when_owner_dies {
            self.kill_special_objects(index, a.slot);
            // killSpecialObjects: the laser goes and the primary weapon is locked.
            if kind_of(self.power_kind(&data.power)) == Some(Kind::LaserMissiles) {
                self.set_weapon_lock(index, 0, false);
            }
        }
    }
    /// `~SpecialAbilityUpdate` (onExit(TRUE)) for every ability module of a destroyed
    /// object.
    pub(super) fn abilities_destroyed(&mut self, index: usize) {
        let o = self.objects[index].as_ref().unwrap();
        let slots: Vec<usize> = o
            .modules
            .iter()
            .enumerate()
            .filter_map(|(slot, m)| match m {
                ModuleData::SpecialAbility { data, .. }
                    if !data.special_objects_persistent || !data.persist_when_owner_dies =>
                {
                    Some(slot)
                }
                _ => None,
            })
            .collect();
        for slot in slots {
            self.kill_special_objects(index, slot);
        }
    }
    fn kill_special_objects(&mut self, index: usize, slot: usize) {
        let o = self.objects[index].as_mut().unwrap();
        for id in o.special_objects.remove(&slot).unwrap_or_default() {
            self.queue_destroy(id);
        }
    }
    /// createSpecialObject then initLaser at `target`; false without a special object.
    fn create_ability_laser(
        &mut self,
        index: usize,
        slot: usize,
        data: &AbilityData,
        target: u32,
    ) -> bool {
        if data.special_object.is_empty() {
            return false;
        }
        let Some(special) = self.create_special_object(index, slot, data) else {
            return false;
        };
        let parent = self.objects[index].as_ref().unwrap().actor.id;
        let end = self.center_position(self.object(target).unwrap());
        if let Some(i) = self.index(special) {
            self.objects[i].as_mut().unwrap().ability_laser = Some(AbilityLaser {
                parent,
                bone: data.attach_bone.clone(),
                end,
            });
        }
        true
    }
    /// A laser special object's current laser.
    pub fn ability_laser(&self, id: u32) -> Option<&AbilityLaser> {
        self.object(id)?.ability_laser.as_ref()
    }
    /// `createSpecialObject`: a persistent full list refuses, a transient one is replaced.
    fn create_special_object(
        &mut self,
        index: usize,
        slot: usize,
        data: &AbilityData,
    ) -> Option<u32> {
        let o = self.objects[index].as_ref().unwrap();
        let (id, player, position) = (o.actor.id, o.actor.player, o.position);
        let count = self.special_objects(id, slot).len() as u32;
        if count == data.max_special_objects {
            if data.special_objects_persistent {
                return None;
            }
            self.kill_special_objects(index, slot);
        }
        let angle = self
            .partition
            .as_ref()
            .and_then(|p| p.entry(id))
            .map_or(0.0, |e| e.angle);
        let charge = self.new_payload_object(&data.special_object, player, position, angle)?;
        let o = self.objects[index].as_mut().unwrap();
        let list = o.special_objects.entry(slot).or_default();
        list.retain(|&s| s != charge);
        list.push(charge);
        Some(charge)
    }
    /// `StealthUpdate::markAsDetected()`: detected for the unit's StealthDelay; a disguise
    /// falls.
    pub(super) fn mark_detected(&mut self, index: usize) {
        self.mark_as_detected(index, 0);
    }
    /// `StealthUpdate::markAsDetected(numFrames)`: a disguise falls; detection lasts
    /// the StealthDelay (numFrames 0) or at least numFrames. With
    /// OrderIdleEnemiesToAttackMeUponReveal, every idle unit of a player that sees
    /// the owner as an enemy, within its vision range, checks its mood at once
    /// (`setWakeupIfInRange`).
    pub(super) fn mark_as_detected(&mut self, index: usize, frames: u32) {
        self.reveal_disguise(index);
        let now = self.tick;
        let found = self
            .stealth_rules(index)
            .map(|r| (r.delay, r.order_idle_attack));
        if found.is_none() && frames == 0 {
            return;
        }
        let (delay, order) = found.unwrap_or((0, false));
        let o = self.objects[index].as_mut().unwrap();
        if frames == 0 {
            // Unsigned: the UINT_MAX default delay wraps to the frame before.
            o.detected_until = now.wrapping_add(delay);
        } else if o.detected_until < now + frames {
            o.detected_until = now + frames;
        }
        if !order {
            return;
        }
        let (owner, at) = (o.actor.player, o.position);
        let woken: Vec<usize> = (0..self.objects.len())
            .filter(|&i| {
                self.objects[i].as_ref().is_some_and(|other| {
                    other.ai.is_some() && self.player_enemies(other.actor.player, owner) && {
                        let vision = other
                            .vision_range
                            .unwrap_or(self.templates[other.template].vision_range);
                        let d = [
                            other.position[0] - at[0],
                            other.position[1] - at[1],
                            other.position[2] - at[2],
                        ];
                        (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() <= vision
                    }
                })
            })
            .collect();
        for i in woken {
            let ai = self.objects[i].as_mut().unwrap().ai.as_mut().unwrap();
            ai.wake_up_and_attempt_to_target(now);
        }
    }
    /// `StickyBombUpdate::initStickyBomb`: the charge names its target as producer and sits
    /// on the ground at a specific point (a script's booby trap), at the bomber's feet
    /// on a structure, else on the target's roof.
    pub(super) fn init_sticky_bomb(
        &mut self,
        charge: u32,
        target: u32,
        bomber: Option<u32>,
        specific: Option<[f32; 3]>,
    ) {
        let Some(ci) = self.index(charge) else {
            return;
        };
        let offset = self.sticky_data(ci).map_or(10.0, |d| d.offset_z);
        let t = self.object(target).unwrap();
        let immobile = self.templates[t.template].is_kind_of("IMMOBILE");
        let mut position = t.position;
        match bomber.and_then(|b| self.object(b)).filter(|_| immobile) {
            _ if specific.is_some() => {
                position = specific.unwrap();
                position[2] = self.ground_height(position[0], position[1]);
            }
            Some(b) => {
                position = b.position;
                position[2] = self.ground_height(position[0], position[1]);
            }
            None => position[2] += offset,
        }
        let booby =
            self.templates[self.objects[ci].as_ref().unwrap().template].is_kind_of("BOOBY_TRAP");
        // LifetimeUpdate::getDieFrame makes a timed bomb.
        let die = self
            .lifetime_handle(charge)
            .map_or(0, |h| self.scheduler.modules()[h].next_frame());
        let now = self.tick;
        let o = self.objects[ci].as_mut().unwrap();
        o.sticky_target = Some(target);
        o.sticky_frames = (die, now);
        // A timed bomb pings on the whole seconds before it dies, a remote one a
        // second from now and every second after.
        o.sticky_ping = if die > 0 {
            die - die.saturating_sub(now) / 30 * 30
        } else {
            now + 30
        };
        o.producer = target;
        let _ = self.set_position(charge, position);
        if booby && let Some(ti) = self.index(target) {
            self.objects[ti].as_mut().unwrap().booby_trapped = true;
        }
        self.sound(
            charge,
            SoundSource::PerUnit("StickyBombCreated"),
            Some(position),
            None,
        );
    }
    /// `Drawable::drawBombed`'s view of a StickyBombUpdate: its living target, the
    /// detonation frame of a timed bomb (None for a remote charge) and the frame the
    /// bomb was set.
    pub fn sticky_bomb(&self, id: u32) -> Option<(u32, Option<u32>, u32)> {
        let o = self.object(id)?;
        let target = o.sticky_target.filter(|&t| self.object(t).is_some())?;
        let (die, since) = o.sticky_frames;
        Some((target, (die > 0).then_some(die), since))
    }
    pub(super) fn sticky_data(&self, index: usize) -> Option<StickyData> {
        self.objects[index]
            .as_ref()?
            .modules
            .iter()
            .find_map(|m| match m {
                ModuleData::StickyBomb { data, .. } => Some(data.clone()),
                _ => None,
            })
    }
    /// `StickyBombUpdate::update`: a dead target takes the charge with it; the charge
    /// follows a mobile target and stays on the ground by a structure.
    pub(super) fn update_sticky_bombs(&mut self) {
        let bombs: Vec<(u32, u32)> = self
            .objects()
            .filter_map(|o| Some((o.actor.id, o.sticky_target?)))
            .collect();
        for (bomb, target) in bombs {
            if let Some(t) = self.object(target) {
                if Self::effectively_dead(t) {
                    self.queue_destroy(bomb);
                    continue;
                }
                let immobile = self.templates[t.template].is_kind_of("IMMOBILE");
                let at = t.position;
                let Some(bi) = self.index(bomb) else {
                    continue;
                };
                let offset = self.sticky_data(bi).map_or(10.0, |d| d.offset_z);
                let mut position = self.objects[bi].as_ref().unwrap().position;
                if immobile {
                    position[2] = self.ground_height(position[0], position[1]);
                } else {
                    position = [at[0], at[1], at[2] + offset];
                }
                let _ = self.set_position(bomb, position);
            }
            // The UnitBombPing countdown, with or without a target.
            let now = self.tick;
            let Some(bi) = self.index(bomb) else {
                continue;
            };
            let o = self.objects[bi].as_mut().unwrap();
            if now >= o.sticky_ping {
                o.sticky_ping += 30;
                self.sound(bomb, SoundSource::PerUnit("UnitBombPing"), None, None);
            }
        }
    }
    /// `StickyBombUpdate::detonate`: a GeometryBasedDamageWeapon hurts everything around
    /// the target (radii grown by its bounding circle); then the charge dies, firing its
    /// death weapon.
    pub(super) fn detonate_sticky_bomb(&mut self, bomb: u32) {
        let Some(bi) = self.index(bomb) else {
            return;
        };
        let target = self.objects[bi].as_ref().unwrap().sticky_target;
        let data = self.sticky_data(bi);
        if let (Some(weapon), Some(t)) = (
            data.as_ref().and_then(|d| d.weapon.clone()),
            target.and_then(|t| self.object(t)),
        ) && let Some(w) = self.retained.temp_weapons.get(&weapon).cloned()
        {
            let g = self.retained.geometries[t.template];
            let circle = bounding_circle(g);
            let (primary, secondary) = (w.primary_radius + circle, w.secondary_radius + circle);
            let center = t.position;
            let victims: Vec<(u32, f32)> = self
                .objects()
                .filter(|v| !Self::effectively_dead(v))
                .filter_map(|v| {
                    let vg = self.retained.geometries[v.template];
                    let reach = bounding_circle(vg);
                    let d = ((v.position[0] - center[0]).powi(2)
                        + (v.position[1] - center[1]).powi(2)
                        + (v.position[2] - center[2]).powi(2))
                    .sqrt()
                        - reach;
                    (d <= primary.max(secondary)).then_some((v.actor.id, d))
                })
                .collect();
            for (victim, d) in victims {
                let amount = if d <= primary {
                    w.damage
                } else {
                    w.secondary_damage
                };
                self.damage_from(victim, bomb, amount, w.damage_type, &w.death_type);
            }
            if let Some(fx) = data.and_then(|d| d.fx) {
                self.effects.push(Effect {
                    object: None,
                    fx,
                    position: center,
                    angle: None,
                    player: None,
                    concealed_by: vec![],
                    radius: secondary,
                });
            }
        }
        if let Some(t) = target.and_then(|t| self.index(t))
            && self.templates[self.objects[bi].as_ref().unwrap().template].is_kind_of("BOOBY_TRAP")
        {
            self.objects[t].as_mut().unwrap().booby_trapped = false;
        }
        self.kill_object(bomb);
    }
    /// Missing or effectively dead.
    pub(super) fn dead_id(&self, id: u32) -> bool {
        self.object(id).is_none_or(Self::effectively_dead)
    }
    /// `attemptDamage` from a callback without an event sink: events wait for the frame end.
    pub(super) fn damage_from(
        &mut self,
        victim: u32,
        source: u32,
        amount: f32,
        damage_type: crate::damage_types::DamageType,
        death: &str,
    ) {
        let Some(j) = self.index(victim) else {
            return;
        };
        let v = self.objects[j].as_ref().unwrap();
        if !v.has_body || Self::effectively_dead(v) {
            return;
        }
        let mut events = vec![];
        if let Some((j, hit)) = self.hit_from(source, j, amount, damage_type) {
            self.finish_hit(source, j, hit, death, &mut |e| events.push(e));
        }
        self.deferred_events.extend(events);
    }
    /// `Object::checkAndDetonateBoobyTrap`: the nearest booby trap on this object (on its
    /// side of the map edge) goes off, unless its owner counts the victim's team as allies.
    pub(super) fn check_and_detonate_booby_trap(&mut self, id: u32, victim: Option<u32>) -> bool {
        let Some(o) = self.object(id).filter(|o| o.booby_trapped) else {
            return false;
        };
        let g = self.retained.geometries[o.template];
        let reach = BOOBY_TRAP_SCAN_RANGE + bounding_circle(g);
        let at = o.position;
        let side = self.off_map(at);
        let trap = self
            .objects()
            .filter(|b| {
                b.producer == id
                    && self.templates[b.template].is_kind_of("BOOBY_TRAP")
                    && self.off_map(b.position) == side
            })
            .map(|b| {
                let d =
                    rgenerals_compat::numeric::hypot(b.position[0] - at[0], b.position[1] - at[1]);
                (d, b)
            })
            .filter(|(d, _)| *d <= reach)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((trap, owner)) = trap.map(|(_, b)| (b.actor.id, b.actor.player)) else {
            return false;
        };
        // "Friends don't touch friends boobies."
        if victim.and_then(|v| self.object(v)).is_some_and(|v| {
            self.player_object_relationship(owner, v) == crate::players::Relationship::Allies
        }) {
            return false;
        }
        self.detonate_sticky_bomb(trap);
        true
    }
    /// `Object::defect` for a captured structure: its production is refunded, its power
    /// and team follow the new owner, and it looks for them.
    /// Anything parked at it defects too (`defectAllParkedUnits`), as do the mines it
    /// produced.
    pub(super) fn capture_object(&mut self, target: u32, player: u32, detection: u32) {
        self.cancel_all_production(target);
        // Before setTeam, against the old owner, between playable sides only.
        if let Some(old) = self.object(target).map(|o| o.actor.player)
            && self.playable_side(old)
            && self.playable_side(player)
        {
            self.notices.push(Notice::Infiltration {
                target,
                player: old,
                radar_data: true,
            });
        }
        self.set_object_team(target, player);
        self.kick_out_on_capture(target);
        self.defect_all_parked_units(target, player, detection);
        let mines: Vec<u32> = self
            .objects
            .iter()
            .flatten()
            .filter(|m| m.producer == target && self.templates[m.template].is_kind_of("MINE"))
            .map(|m| m.actor.id)
            .collect();
        for mine in mines {
            self.set_object_team(mine, player);
        }
    }
    /// `Radar::tryInfiltrationEvent` against the target's owner.
    pub(super) fn infiltration(&mut self, target: u32) {
        if let Some(player) = self.object(target).map(|o| o.actor.player) {
            self.notices.push(Notice::Infiltration {
                target,
                player,
                radar_data: false,
            });
        }
    }
    /// `Player::isPlayableSide` (PlayerTemplate PlayableSide); a scenario player
    /// without a map side record plays a lobby faction.
    pub(super) fn playable_side(&self, player: u32) -> bool {
        self.players
            .as_ref()
            .and_then(|r| r.player(player))
            .is_none_or(|p| p.playable)
    }
    /// `Object::defect`'s `isKickOutOnCapture` then `removeAllContained`: every
    /// container but a tunnel, cave or unredirected Overlord drops its riders (an
    /// Overlord's bunker drops the bunker's). The Helix's outside portable stays.
    fn kick_out_on_capture(&mut self, target: u32) {
        let Some(data) = self.object(target).and_then(Self::transport_data_of) else {
            return;
        };
        if data.tunnel.is_some()
            || (data.overlord.is_some() && self.redirected_contain(target).is_none())
        {
            return;
        }
        let portable = self.object(target).and_then(|o| o.portable_rider);
        for rider in self.riders(target) {
            if Some(rider) != portable {
                self.remove_from_contain(target, rider, false);
            }
        }
    }
    /// `ParkingPlaceBehavior/FlightDeckBehavior::defectAllParkedUnits`: an aircraft
    /// that is airborne (and not taking off or landing) loses its space and producer
    /// to the new owner; every other living occupant defects with the airfield.
    fn defect_all_parked_units(&mut self, airfield: u32, player: u32, detection: u32) {
        let Some(p) = self.parking_state(airfield) else {
            return;
        };
        let occupants: Vec<u32> = p.spaces.iter().map(|s| s.0).filter(|&o| o != 0).collect();
        for occupant in occupants {
            let Some(o) = self.object(occupant) else {
                continue;
            };
            if Self::effectively_dead(o) {
                continue;
            }
            let landing = o.ai.as_ref().is_some_and(|a| a.jet_takeoff_or_landing());
            if self.height_above_terrain(o) > 0.0 && !landing {
                if o.actor.player != player {
                    let produced = o.producer == airfield;
                    self.release_space(airfield, occupant);
                    if produced && let Some(index) = self.index(occupant) {
                        self.objects[index].as_mut().unwrap().producer = 0;
                    }
                }
            } else {
                self.defect(occupant, player, detection);
            }
        }
        self.parking_state(airfield);
    }
    /// `Object::setTeam` to `player`'s default team: power follows the owner
    /// (becomingTeamMember), a derrick may pay its capture bonus, the object looks
    /// for its new owner and, on a change of owner, runs `Object::onCapture`. False
    /// when the object is gone.
    pub(super) fn set_object_team(&mut self, target: u32, player: u32) -> bool {
        let Some(index) = self.index(target) else {
            return false;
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
        o.set_team_instance(
            team.filter(|_| teams).map(|t| t as u32),
            &mut self.team_joins,
        );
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
        // OverchargeBehavior::onCapture: an enabled overcharge's bonus changes owner.
        if old != player
            && complete
            && let Some(o) = self.objects[index].as_ref()
            && o.overcharge
            && !o.disabled(self.tick)
            && let Some(c) = self.construction.as_mut()
        {
            let bonus = c.specs[template].energy_bonus;
            for (who, sign) in [(old, -1), (player, 1)] {
                if let Some(p) = c.report.players.get_mut(&who) {
                    p.production += sign * bonus;
                }
            }
        }
        if old != player {
            self.capture_power_bonus(index, old, player);
        }
        self.award_capture_bonus(index, player);
        self.handle_shroud(target);
        // HelixContain::onCapture: so does its portable structure.
        if old != player
            && self.transport_data(index).is_some_and(|d| d.helix)
            && let Some(rider) = self.objects[index].as_ref().unwrap().portable_rider
        {
            self.set_object_team(rider, player);
        }
        // OverlordContain::onCapture: the front of its own contain list (the carried
        // portable structure, not the bunker's riders) changes sides too.
        if old != player
            && self
                .transport_data(index)
                .is_some_and(|d| d.overlord.is_some())
            && let Some(&rider) = self.objects[index]
                .as_ref()
                .unwrap()
                .contain
                .as_ref()
                .and_then(|c| c.riders.first())
        {
            self.set_object_team(rider, player);
        }
        // Object::onCapture: "Everybody chills when they're captured", the new owner's
        // score keeper, TransportContain::onCapture, and "the skirmish ai doesn't know
        // what to do with captured faction buildings except sell them."
        if old != player {
            // TechBuildingBehavior::onCapture re-evaluates next frame.
            self.wake_tech_building(index);
            self.idle_object(target);
            self.score_captured(target, player);
            self.transport_on_capture(index);
            let skirmish = self
                .ai_index(player)
                .is_some_and(|i| !self.ai_ref(i).mission);
            if skirmish
                && self
                    .object(target)
                    .is_some_and(|o| self.faction_structure(o))
            {
                self.sell_object(target);
            }
        }
        true
    }
    /// `Object::setDisabledUntil(DISABLED_HACKED)`; the first disabling edge takes a
    /// power plant's production away (`onDisabledEdge`).
    pub(super) fn set_hacked_until(&mut self, index: usize, frame: u32) {
        let now = self.tick;
        if frame > now {
            self.power_disable_sound(index, super::emp::PowerDisable::Hacked, true);
        }
        let o = self.objects[index].as_mut().unwrap();
        let changed = o.hacked_until != frame;
        o.hacked_until = frame;
        o.hacked = frame > now;
        self.sync_disabled_edge(index);
        if changed {
            self.disable_dependents(index, true, |w, i| w.set_hacked_until(i, frame));
        }
    }
    /// `Object::onDisabledEdge` when the object's disabledness (any type) changed
    /// since its last edge: a power plant's production leaves or returns, and spy
    /// vision ends for good or may start again. Radar counts only enabled objects
    /// (`has_radar`) and dozers drop their task when their AI is skipped.
    pub(super) fn sync_disabled_edge(&mut self, index: usize) {
        let now = self.tick;
        let Some(o) = self.objects[index].as_mut() else {
            return;
        };
        let is = o.disabled(now);
        if is == o.disabled_edge {
            return;
        }
        o.disabled_edge = is;
        self.disabled_power_edge(index, is);
        self.spy_vision_disabled_edge(index, is);
    }
    /// `Object::checkDisabledStatus` for DISABLED_HACKED and DISABLED_EMP, at the
    /// end of the frame, then the edges of every other disabled change.
    pub(super) fn update_hacked(&mut self) {
        let now = self.tick;
        for index in 0..self.objects.len() {
            let Some(o) = self.objects[index].as_mut() else {
                continue;
            };
            let hack_ends = o.hacked && now >= o.hacked_until;
            let emp_ends = o.emp_until != 0 && now >= o.emp_until;
            // clearDisabled in DisabledType order: HACKED before EMP.
            if hack_ends {
                self.power_disable_sound(index, super::emp::PowerDisable::Hacked, false);
                self.objects[index].as_mut().unwrap().hacked = false;
            }
            if emp_ends {
                self.power_disable_sound(index, super::emp::PowerDisable::Emp, false);
                self.objects[index].as_mut().unwrap().emp_until = 0;
            }
            self.sync_disabled_edge(index);
        }
    }
    /// `onDisabledEdge`'s power adjustment: a producer's EnergyProduction (and an
    /// upgraded or overcharged plant's bonus) leaves while it is disabled.
    pub(super) fn disabled_power_edge(&mut self, index: usize, disabling: bool) {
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
        // Object::onDisabledEdge also takes an active overcharge's bonus.
        let bonuses = i32::from(upgraded) + i32::from(o.overcharge);
        let Some(c) = &mut self.construction else {
            return;
        };
        let spec = &c.specs[template];
        if spec.energy <= 0 {
            return;
        }
        let amount = spec.energy + bonuses * spec.energy_bonus;
        let Some(p) = c.report.players.get_mut(&player) else {
            return;
        };
        p.production += if disabling { -amount } else { amount };
        let brown_out = p.production < p.consumption;
        self.power_brown_out(player, brown_out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::objects::bonus::tests::{spec, world};

    /// Source-derived SpecialAbilityUpdate::calcSleepTime and validateSpecialObjects:
    /// an inactive module sleeps and keeps counting a charge that is gone (a Tank
    /// Hunter's TNT), unless AlwaysValidateSpecialObjects keeps it awake (Burton);
    /// the next update of a started ability drops it.
    #[test]
    fn sleeping_ability_counts_charges_that_are_gone() {
        let data = |always: bool| -> AbilityData {
            serde_json::from_value(serde_json::json!({
                "power": "power", "start_range": 0.0, "abort_range": 0.0, "unpack": 0,
                "pack": 0, "variation": 0.0, "preparation": 0, "persistent": 0,
                "effect_duration": 0, "award_xp": 0, "skill_points": -1, "flee_range": 0.0,
                "flip_after_pack": false, "flip_after_unpack": false,
                "skip_packing_with_no_target": false, "special_object": "charge",
                "max_special_objects": 8, "special_objects_persistent": true,
                "always_validate": always, "persist_when_owner_dies": false,
                "lose_stealth_on_trigger": false, "pre_trigger_unstealth": 0,
                "persistence_requires_recharge": false,
            }))
            .unwrap()
        };
        let unit = |name: &str, always: bool| ThingTemplate {
            name: name.into(),
            modules: vec![spec(
                ModuleData::SpecialAbility {
                    tag: "ability".into(),
                    data: data(always),
                },
                vec![],
            )],
            ..Default::default()
        };
        let mut w = world(
            vec![unit("hunter", false), unit("burton", true)],
            &[crate::partition::Geometry {
                shape: crate::partition::Shape::Sphere,
                small: false,
                major: 5.0,
                minor: 5.0,
            }; 2],
            &[("hunter", [50.0, 50.0, 0.0]), ("burton", [90.0, 50.0, 0.0])],
        );
        // Charge 999 is gone; charge 2 (Burton himself) still exists.
        for id in [1, 2] {
            let index = w.index(id).unwrap();
            w.objects[index]
                .as_mut()
                .unwrap()
                .special_objects
                .insert(0, vec![999, 2]);
        }
        assert_eq!(w.special_objects(1, 0), [999, 2]);
        assert_eq!(w.special_objects(2, 0), [2]);
        // A started ability validates on its update.
        let index = w.index(1).unwrap();
        w.validate_special_objects(index, 0);
        let o = w.objects[index].as_mut().unwrap();
        assert_eq!(o.special_objects[&0], [2]);
    }
}
