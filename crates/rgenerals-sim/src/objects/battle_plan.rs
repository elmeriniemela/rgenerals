//! `BattlePlanUpdate`: a Strategy Center's plan transitions and `Player::changeBattlePlan`'s
//! army bonuses. See docs/UPGRADES.md#battle-plans.
use super::*;

fn preserve_ratio() -> u8 {
    1
}

/// `BattlePlanUpdateModuleData`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Data {
    pub power: String,
    /// Bombardment, HoldTheLine and SearchAndDestroy animation times in frames.
    pub animation: [u32; 3],
    pub idle: u32,
    pub valid: Vec<String>,
    pub invalid: Vec<String>,
    pub paralyze: u32,
    pub hold_armor: f32,
    pub hold_max_health: f32,
    /// StrategyCenterHoldTheLineMaxHealthChangeType (PRESERVE_RATIO by default).
    #[serde(default = "preserve_ratio")]
    pub hold_change: u8,
    /// SearchAndDestroyPlanSightRangeScalar (the army) and
    /// StrategyCenterSearchAndDestroySightRangeScalar/DetectsStealth (the center).
    pub sight: f32,
    pub center_sight: f32,
    pub center_detects: bool,
}
/// `TransitionStatus`.
#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Status {
    #[default]
    Idle,
    Unpacking,
    Active,
    Packing,
}
/// One Strategy Center's state; plans are 1 bombardment, 2 hold the line, 3 search and
/// destroy, 0 none.
#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct State {
    pub current: u8,
    pub desired: u8,
    pub affecting: u8,
    pub status: Status,
    pub next_ready: u32,
    /// `m_centeringTurret`.
    pub centering: bool,
}
/// `Player::m_battlePlanBonuses` as `changeBattlePlan` keeps them.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PlayerPlans {
    pub counts: [i32; 3],
    pub armor: f32,
    /// The product of the applied sight range scalars, for new objects.
    pub sight: f32,
    pub valid: Vec<String>,
    pub invalid: Vec<String>,
}
impl Default for PlayerPlans {
    fn default() -> Self {
        Self {
            counts: [0; 3],
            armor: 1.0,
            sight: 1.0,
            valid: vec![],
            invalid: vec![],
        }
    }
}
/// WEAPONBONUSCONDITION_BATTLEPLAN_* in `TheWeaponBonusNames`.
const FLAG_BASE: u32 = 12;

impl World {
    fn valid_for_plan(t: &ThingTemplate, plans: &PlayerPlans) -> bool {
        plans.valid.iter().any(|k| t.is_kind_of(k))
            && !plans.invalid.iter().any(|k| t.is_kind_of(k))
    }
    /// The army's weapon bonus conditions.
    pub(super) fn battle_plan_flags(&self, o: &Object) -> u32 {
        let Some(plans) = self.battle_plans.get(&o.actor.player) else {
            return 0;
        };
        if !Self::valid_for_plan(&self.templates[o.template], plans) {
            return 0;
        }
        (0..3)
            .filter(|&i| plans.counts[i] > 0)
            .fold(0, |bits, i| bits | (1 << (FLAG_BASE + i as u32)))
    }
    /// The Object constructor's `applyBattlePlanBonusesForObject`: a new member of an
    /// army with active plans gets their sight scalar.
    pub(super) fn battle_plan_new_object(&mut self, index: usize) {
        let o = self.objects[index].as_ref().unwrap();
        let t = &self.templates[o.template];
        let Some(plans) = self.battle_plans.get(&o.actor.player) else {
            return;
        };
        if plans.counts.iter().any(|&c| c > 0)
            && !t.is_kind_of("PROJECTILE")
            && Self::valid_for_plan(t, plans)
        {
            let sight = plans.sight;
            self.objects[index].as_mut().unwrap().sight_scalar *= sight;
        }
    }
    /// `applyBattlePlanBonusesForPlayerObjects`' sight range part: every member (not
    /// projectiles) of the player's army.
    fn scale_army_sight(&mut self, player: u32, scalar: f32) {
        let plans = self.battle_plans.get_mut(&player).unwrap();
        plans.sight *= scalar;
        if scalar == 1.0 {
            return;
        }
        let plans = &self.battle_plans[&player];
        let army: Vec<u32> = self
            .objects()
            .filter(|o| {
                let t = &self.templates[o.template];
                o.actor.player == player
                    && !t.is_kind_of("PROJECTILE")
                    && Self::valid_for_plan(t, plans)
            })
            .map(|o| o.actor.id)
            .collect();
        for id in army {
            self.scale_sight(id, scalar);
        }
    }
    /// HoldTheLine's armor damage scalar for a member of the army.
    pub(super) fn battle_plan_armor_scalar(&self, o: &Object) -> f32 {
        match self.battle_plans.get(&o.actor.player) {
            Some(plans)
                if plans.counts[1] > 0
                    && Self::valid_for_plan(&self.templates[o.template], plans) =>
            {
                plans.armor
            }
            _ => 1.0,
        }
    }
    /// The plan a Strategy Center has chosen (the button's check mark).
    pub fn battle_plan_desired(&self, id: u32) -> Option<u8> {
        let o = self.object(id)?;
        o.modules
            .iter()
            .any(|m| matches!(m, ModuleData::BattlePlan { .. }))
            .then_some(o.battle_plan.desired)
    }
    /// `BattlePlanUpdate::getActiveBattlePlan`: the plan affecting the army while
    /// active, else 0 (PLANSTATUS_NONE).
    pub fn active_battle_plan(&self, id: u32) -> Option<u8> {
        let o = self.object(id)?;
        self.battle_plan_desired(id)?;
        let p = o.battle_plan;
        Some(if p.status == Status::Active {
            p.affecting
        } else {
            0
        })
    }
    /// BattlePlanUpdate's current animation phase and configured loop duration.
    pub fn battle_plan_state(&self, id: u32) -> Option<(State, u32)> {
        let o = self.object(id)?;
        if Self::effectively_dead(o) {
            return None;
        }
        o.modules.iter().find_map(|m| match m {
            ModuleData::BattlePlan { data, .. } => Some((
                o.battle_plan,
                data.animation[usize::from(o.battle_plan.current.max(1)) - 1],
            )),
            _ => None,
        })
    }
    /// `initiateIntentToDoSpecialPower`: OPTION_ONE..THREE choose the plan.
    pub(super) fn choose_battle_plan(&mut self, id: u32, power: &str, option: u8) {
        let Some(index) = self.index(id) else { return };
        let o = self.objects[index].as_mut().unwrap();
        let matches = o
            .modules
            .iter()
            .any(|m| matches!(m, ModuleData::BattlePlan { data, .. } if data.power == power));
        if matches && (1..=3).contains(&option) {
            o.battle_plan.desired = option;
            let player = o.actor.player;
            self.academy_battle_plan(player);
        }
    }
    /// `BattlePlanUpdate::update`: idle, unpack, active, pack.
    pub(super) fn update_battle_plan(&mut self, index: usize, slot: usize) -> u32 {
        let now = self.tick;
        let o = self.objects[index].as_ref().unwrap();
        let ModuleData::BattlePlan { data, .. } = &o.modules[slot] else {
            return SLEEP_FOREVER;
        };
        let data = data.clone();
        let mut s = o.battle_plan;
        if Self::effectively_dead(o) {
            let id = o.actor.id;
            self.battle_plan_sounds(id, s.status, Status::Idle, s.current);
            self.set_battle_plan(index, &data, 0);
            return SLEEP_FOREVER;
        }
        if s.next_ready > now {
            return SLEEP_NONE;
        }
        let animation = |plan: u8| data.animation[usize::from(plan.max(1)) - 1];
        let old = s.status;
        match s.status {
            Status::Idle => {
                if s.desired != 0 {
                    s.current = s.desired;
                    s.status = Status::Unpacking;
                    s.next_ready = now + animation(s.current);
                }
            }
            Status::Unpacking => {
                s.status = Status::Active;
                self.set_battle_plan(index, &data, s.current);
                if s.current == 1 {
                    self.objects[index].as_mut().unwrap().turret_disabled = false;
                }
            }
            // Bombardment centers the turret before packing up.
            Status::Active if s.current != s.desired && s.current == 1 => {
                let o = self.objects[index].as_ref().unwrap();
                let natural = self.under_construction_site(o.actor.id)
                    || o.ai.as_ref().is_some_and(|ai| ai.turret_natural());
                if natural {
                    s.status = Status::Packing;
                    s.next_ready = now + animation(s.current);
                    self.set_battle_plan(index, &data, 0);
                    s.centering = false;
                    self.objects[index].as_mut().unwrap().turret_disabled = true;
                } else if !s.centering {
                    let id = o.actor.id;
                    let now = self.tick;
                    self.command(id, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
                        let idle =
                            ai.idle(view, id, rng, effects, ctx, false, false, CommandSource::Ai);
                        ai.recenter_turret(now, rng);
                        idle
                    });
                    s.centering = true;
                }
            }
            Status::Active => {
                if s.current != s.desired {
                    s.status = Status::Packing;
                    s.next_ready = now + animation(s.current);
                    self.set_battle_plan(index, &data, 0);
                }
            }
            Status::Packing => {
                s.status = Status::Idle;
                s.next_ready = now + data.idle;
            }
        }
        if s.status != old {
            let id = self.objects[index].as_ref().unwrap().actor.id;
            self.battle_plan_sounds(id, old, s.status, s.current);
        }
        let affecting = self.objects[index].as_ref().unwrap().battle_plan.affecting;
        s.affecting = affecting;
        self.objects[index].as_mut().unwrap().battle_plan = s;
        SLEEP_NONE
    }
    /// `BattlePlanUpdate::setStatus`'s sounds: the old status's loop stops, the new one
    /// starts (a pack sound plays only when the plan's unpack sound is named, as the
    /// original tests), and unpacking announces the plan at the building.
    fn battle_plan_sounds(&mut self, id: u32, old: Status, new: Status, plan: u8) {
        const M: &str = "BattlePlanUpdate";
        let [unpack, pack, announce] = match plan {
            1 => [
                "BombardmentPlanUnpackSoundName",
                "BombardmentPlanPackSoundName",
                "BombardmentAnnouncementName",
            ],
            2 => [
                "HoldTheLinePlanUnpackSoundName",
                "HoldTheLinePlanPackSoundName",
                "HoldTheLineAnnouncementName",
            ],
            3 => [
                "SearchAndDestroyPlanUnpackSoundName",
                "SearchAndDestroyPlanPackSoundName",
                "SearchAndDestroyAnnouncementName",
            ],
            _ => return,
        };
        let idle = "SearchAndDestroyPlanIdleLoopSoundName";
        let pack = SoundSource::Module {
            module: M,
            field: pack,
            require: unpack,
        };
        match old {
            Status::Unpacking => self.sound_loop(id, SoundSource::module(M, unpack), false),
            Status::Active if plan == 3 => self.sound_loop(id, SoundSource::module(M, idle), false),
            Status::Packing => self.sound_loop(id, pack.clone(), false),
            _ => {}
        }
        match new {
            Status::Unpacking => {
                self.notices.push(Notice::BattlePlan { object: id, plan });
                self.sound_loop(id, SoundSource::module(M, unpack), true);
                let at = self.object(id).map(|o| o.position);
                self.sound(id, SoundSource::module(M, announce), at, None);
            }
            Status::Active if plan == 3 => self.sound_loop(id, SoundSource::module(M, idle), true),
            Status::Packing => self.sound_loop(id, pack, true),
            _ => {}
        }
    }
    /// `BattlePlanUpdate::setBattlePlan`: remove the old plan's bonuses, paralyze the army
    /// when a plan ends, grant the new one's.
    fn set_battle_plan(&mut self, index: usize, data: &Data, plan: u8) {
        let o = self.objects[index].as_mut().unwrap();
        let player = o.actor.player;
        let old = std::mem::replace(&mut o.battle_plan.affecting, plan);
        if old == plan {
            return;
        }
        let plans = self.battle_plans.entry(player).or_default();
        plans.valid.clone_from(&data.valid);
        plans.invalid.clone_from(&data.invalid);
        plans.armor = data.hold_armor;
        if old != 0 {
            plans.counts[usize::from(old) - 1] -= 1;
        }
        let id = o.actor.id;
        // Search and Destroy: the last plan's removal inverts the army's sight bonus;
        // the center loses its own and stops detecting.
        if old == 3 {
            if self.battle_plans[&player].counts[2] == 0 {
                self.scale_army_sight(player, 1.0 / data.sight.max(0.01));
            }
            if data.center_sight != 1.0 {
                self.scale_sight(id, 1.0 / data.center_sight);
            }
            if data.center_detects {
                self.set_detector_enabled(index, false);
            }
        }
        if plan == 3 {
            if data.center_sight != 1.0 {
                self.scale_sight(id, data.center_sight);
            }
            if data.center_detects {
                self.set_detector_enabled(index, true);
            }
        }
        let plans = self.battle_plans.get_mut(&player).unwrap();
        if plan != 0 {
            plans.counts[usize::from(plan) - 1] += 1;
        }
        if plan == 3 && plans.counts[2] == 1 {
            self.scale_army_sight(player, data.sight);
        }
        // HoldTheLine scales the Strategy Center's own maximum health
        // (StrategyCenterHoldTheLineMaxHealthChangeType).
        let scale = match (old, plan) {
            _ if data.hold_max_health == 1.0 => None,
            (2, _) => Some(1.0 / data.hold_max_health),
            (_, 2) => Some(data.hold_max_health),
            _ => None,
        };
        if let Some(scale) = scale {
            let maximum = self.objects[index].as_ref().unwrap().max_health * scale;
            self.set_max_health(index, maximum, data.hold_change);
        }
        if plan == 0 {
            let until = self.tick + data.paralyze;
            let army: Vec<usize> = (0..self.objects.len())
                .filter(|&i| {
                    self.objects[i].as_ref().is_some_and(|other| {
                        let t = &self.templates[other.template];
                        other.actor.player == player
                            && data.valid.iter().any(|k| t.is_kind_of(k))
                            && !data.invalid.iter().any(|k| t.is_kind_of(k))
                    })
                })
                .collect();
            for i in army {
                self.objects[i].as_mut().unwrap().paralyzed_until = until;
            }
        }
    }
}
