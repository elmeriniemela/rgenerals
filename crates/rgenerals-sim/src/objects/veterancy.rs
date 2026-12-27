//! World integration of veterancy: `Object::scoreTheKill` experience credit,
//! `ExperienceTracker::addExperiencePoints`, `Object::onVeterancyLevelChanged`
//! (health scaling, weapon bonus conditions, `Weapon::onWeaponBonusChange`).
//! See docs/UPGRADES.md.
use super::*;
use crate::veterancy::{self as vet, Bonus, Rules};
use rgenerals_compat::numeric::real_to_int_floor;

/// WEAPONBONUSCONDITION_TARGET_FAERIE_FIRE's bit in `TheWeaponBonusNames`.
const TARGET_FAERIE_FIRE: u32 = 22;

impl World {
    /// Prepare the global veterancy data once, before simulation.
    pub fn enable_veterancy(&mut self, rules: Rules) -> Result<(), String> {
        if self.veterancy.is_some()
            || self.tick != 0
            || rules.condition_bits.iter().any(|&b| b >= 32)
            || rules
                .weapon_bonus
                .0
                .iter()
                .any(|b| b.0.iter().any(|v| !v.is_finite() || *v <= 0.0))
            || rules.health.iter().any(|v| !v.is_finite() || *v <= 0.0)
            || rules
                .solo_health
                .iter()
                .flatten()
                .any(|v| !v.is_finite() || *v <= 0.0)
            || rules.solo_bits.iter().flatten().any(|&b| b >= 32)
        {
            return Err("veterancy must be prepared once with finite positive data".into());
        }
        let mut identity = Crc::default();
        identity.update(&self.config_crc.to_le_bytes());
        identity.update(b"veterancy-v1");
        identity.update(&serde_json::to_vec(&rules).map_err(|e| e.to_string())?);
        self.config_crc = identity.value();
        self.veterancy = Some(rules);
        // The world's initial objects took their difficulty bonus flag before the
        // GameData factors were known; initObject applies them at once.
        for index in 0..self.objects.len() {
            if self.objects[index]
                .as_ref()
                .is_some_and(|o| o.difficulty_bonus)
            {
                self.objects[index].as_mut().unwrap().difficulty_bonus = false;
                self.set_receiving_difficulty_bonus(index, true);
            }
        }
        Ok(())
    }
    pub fn veterancy_rules(&self) -> Option<&Rules> {
        self.veterancy.as_ref()
    }
    /// (experience, level) of an object.
    pub fn veterancy_of(&self, id: u32) -> Option<(i32, u8)> {
        self.object(id).map(|o| (o.experience, o.level))
    }
    pub fn max_health_of(&self, id: u32) -> Option<f32> {
        self.object(id).map(|o| o.max_health)
    }
    /// `Object::getWeaponBonusCondition` as the veterancy level, a garrison, upgrades,
    /// the bonus modules, battle plans and a faerie-fired target set it (WEAPONBONUSCONDITION_GARRISONED
    /// is bit 0).
    pub(super) fn weapon_bonus_flags(&self, index: usize) -> u32 {
        let o = self.objects[index].as_ref().unwrap();
        let level = self
            .veterancy
            .as_ref()
            .map_or(0, |rules| rules.flags(o.level));
        level
            | u32::from(o.garrisoned)
            | o.bonus_condition
            | (u32::from(o.drone_spotting) << 6)
            | (u32::from(o.target_faerie_fire) << TARGET_FAERIE_FIRE)
            | self.battle_plan_flags(o)
    }
    /// `Object::getWeaponBonusCondition`.
    pub fn weapon_bonus_conditions(&self, id: u32) -> Option<u32> {
        self.index(id).map(|index| self.weapon_bonus_flags(index))
    }
    /// `Weapon::computeBonus` for the weapon `o` holds.
    pub(super) fn weapon_bonus(&self, o: &Object, mut flags: u32) -> Bonus {
        // A container with WeaponBonusPassedToPassengers adds its own conditions.
        if let Some(c) = o.contained_by.and_then(|c| self.index(c))
            && Self::transport_data_of(self.objects[c].as_ref().unwrap())
                .is_some_and(|d| d.bonus_to_passengers)
        {
            flags |= self.weapon_bonus_flags(c);
        }
        match &self.veterancy {
            Some(rules) => rules.compute(
                flags,
                o.weapons(&self.templates)
                    .and_then(|d| d.weapon(o.current_slot.get()))
                    .and_then(|w| w.bonus.as_ref()),
            ),
            None => Bonus::default(),
        }
    }
    /// `Object::scoreTheKill`: the victim's loss and the killer's kill on their score
    /// keepers, then skill points, the cash bounty and experience.
    pub(super) fn score_the_kill(&mut self, killer: u32, victim: usize) {
        let Some(k) = self.index(killer) else { return };
        let v = self.objects[victim].as_ref().unwrap();
        // A victim controller that is not a playable side (PlayerTemplate
        // PlayableSide) counts nothing; map sides like a challenge's AIOpponent count.
        let unplayable = match self.players {
            Some(_) => !self.playable_side(v.actor.player),
            None => v.actor.player >= MAP_PLAYER_BASE,
        };
        if unplayable || self.templates[v.template].is_kind_of("IGNORED_IN_GUI") {
            return;
        }
        let victim_player = v.actor.player;
        let killer_player = self.objects[k].as_ref().unwrap().actor.player;
        // Object::getRelationship(victim).
        let enemies = self.object_relationship(self.objects[k].as_ref().unwrap(), v)
            == crate::players::Relationship::Enemies;
        // Kills of one's own objects are not counted.
        let credited = (enemies && killer_player != victim_player).then_some(killer_player);
        self.score_lost_and_destroyed(victim, credited);
        if !enemies || killer_player == victim_player {
            return;
        }
        let v = self.objects[victim].as_ref().unwrap();
        // None for victims under construction; the value is the victim's, at its level.
        if v.conditions.constructing {
            return;
        }
        let experience = self.templates[v.template].experience;
        let level = usize::from(v.level);
        let value = experience.map_or(0, |e| e.value[level]);
        let skill = experience.map_or(0, |e| e.skill(level));
        self.add_skill_points_for_kill(killer_player, skill);
        self.bounty_for_kill(killer, victim);
        self.add_experience_points(k, value, true);
    }
    /// `ExperienceTracker::addExperiencePoints`; a live experience sink gets the gain
    /// times this tracker's scalar instead.
    pub(super) fn add_experience_points(&mut self, index: usize, gain: i32, scale: bool) {
        let o = self.objects[index].as_ref().unwrap();
        if let Some(sink) = o.experience_sink.and_then(|s| self.index(s)) {
            let gain = (gain as f32 * o.experience_scalar) as i32;
            return self.add_experience_points(sink, gain, scale);
        }
        let Some(experience) = self.templates[o.template]
            .experience
            .filter(|e| e.trainable)
        else {
            return; // not trainable
        };
        let old = o.level;
        // canScaleForBonus: the ExperienceTracker scalar (ExperienceScalarUpgrade).
        let gain = if scale {
            (gain as f32 * o.experience_scalar) as i32
        } else {
            gain
        };
        let total = o.experience + gain;
        let new = vet::level_for(&experience.required, total);
        let o = self.objects[index].as_mut().unwrap();
        o.experience = total;
        o.level = new;
        if old != new {
            self.on_veterancy_level_changed(index, old, new, true);
        }
    }
    /// VeterancyGainCreate::onCreate: a trainable object of a player with the science
    /// (or any player without one) starts at least at the level.
    pub(super) fn veterancy_gain_create(&mut self, index: usize) {
        let o = self.objects[index].as_ref().unwrap();
        let player = o.actor.player;
        let trainable = self.templates[o.template]
            .experience
            .is_some_and(|e| e.trainable);
        let gains: Vec<(u8, Option<String>)> = o
            .modules
            .iter()
            .filter_map(|m| match m {
                ModuleData::VeterancyGain { level, science, .. } => Some((*level, science.clone())),
                _ => None,
            })
            .collect();
        for (level, science) in gains {
            if trainable && science.is_none_or(|s| self.has_science(player, &s)) {
                self.set_veterancy_level(index, level, true);
            }
        }
    }
    /// `ControlBar::calculateVeterancyOverlayForThing`: the highest StartingLevel of
    /// the template's VeterancyGainCreate modules whose science `player` has (or that
    /// need none), for its build buttons and queue entries; trainability is not asked.
    pub fn creation_veterancy(&self, player: u32, template: &str) -> u8 {
        let Some(t) = self.templates.iter().find(|t| t.name == template) else {
            return 0;
        };
        (t.modules.iter())
            .filter_map(|m| match &m.data {
                ModuleData::VeterancyGain { level, science, .. }
                    if science.as_ref().is_none_or(|s| self.has_science(player, s)) =>
                {
                    Some(*level)
                }
                _ => None,
            })
            .max()
            .unwrap_or(0)
    }
    /// A map object's `objectVeterancy`: a trainable object takes the level.
    pub fn set_map_veterancy(&mut self, id: u32, level: i32) -> Result<(), String> {
        let index = self.index(id).ok_or("veterancy of an unknown object")?;
        if self.tick != 0 {
            return Err("map veterancy is set before the first frame".into());
        }
        let level = u8::try_from(level)
            .ok()
            .filter(|&l| usize::from(l) <= 3)
            .ok_or("map veterancy outside REGULAR..HEROIC")?;
        let o = self.objects[index].as_ref().unwrap();
        if self.templates[o.template]
            .experience
            .is_some_and(|e| e.trainable)
        {
            self.set_veterancy_level(index, level, false);
        }
        Ok(())
    }
    /// `ExperienceTracker::setVeterancyLevel` (and `setMinVeterancyLevel` with `min`):
    /// the level with that level's minimum experience, trainable or not.
    pub(super) fn set_veterancy_level(&mut self, index: usize, level: u8, min: bool) {
        self.set_veterancy_level_with(index, level, min, true);
    }
    /// `setVeterancyLevel(level, provideFeedback)`: without feedback no level-gain
    /// animation plays.
    pub(super) fn set_veterancy_level_with(
        &mut self,
        index: usize,
        level: u8,
        min: bool,
        feedback: bool,
    ) {
        let o = self.objects[index].as_ref().unwrap();
        let old = o.level;
        if old == level || (min && old > level) {
            return;
        }
        let required = self.templates[o.template]
            .experience
            .map_or(0, |e| e.required[usize::from(level)]);
        let o = self.objects[index].as_mut().unwrap();
        o.level = level;
        o.experience = required;
        self.on_veterancy_level_changed(index, old, level, feedback);
    }
    /// `ExperienceTracker::setExperienceAndLevel(experience, FALSE)`: a live experience
    /// sink takes it instead; an untrainable tracker ignores it; the level follows the
    /// experience.
    pub(super) fn set_experience_and_level(&mut self, index: usize, experience: i32) {
        let o = self.objects[index].as_ref().unwrap();
        if let Some(sink) = o.experience_sink.and_then(|s| self.index(s)) {
            return self.set_experience_and_level(sink, experience);
        }
        let Some(rules) = self.templates[o.template]
            .experience
            .filter(|e| e.trainable)
        else {
            return;
        };
        let level = crate::veterancy::level_for(&rules.required, experience);
        let old = o.level;
        let o = self.objects[index].as_mut().unwrap();
        o.experience = experience;
        o.level = level;
        if old != level {
            self.on_veterancy_level_changed(index, old, level, false);
        }
    }
    /// `Object::onVeterancyLevelChanged`.
    fn on_veterancy_level_changed(&mut self, index: usize, old: u8, new: u8, feedback: bool) {
        let o = self.objects[index].as_ref().unwrap();
        let (id, player) = (o.actor.id, o.actor.player);
        if feedback
            && new > old
            && new > 0
            && !self.templates[o.template].is_kind_of("IGNORED_IN_GUI")
        {
            let position = std::array::from_fn(|i| o.position[i] + o.health_box_offset[i]);
            self.notices.push(Notice::LevelGained {
                object: id,
                position,
            });
        }
        // findVeterancyUpgrade: the new level's object upgrade (none for REGULAR).
        self.update_upgrade_modules(index);
        if let Some(level) = ["VETERAN", "ELITE", "HEROIC"].get(usize::from(new).wrapping_sub(1)) {
            self.grant_upgrade(player, id, &format!("Upgrade_Veterancy_{level}"));
        }
        // The level's WEAPONSET_VETERAN/ELITE/HERO flag, and ActiveBody's matching
        // ARMORSET flag; REGULAR clears all three.
        for level in 1..=3u8 {
            let flag = u32::from(level - 1);
            self.set_weapon_set_flag(
                index,
                crate::weapon_set::WEAPONSET_VETERAN + flag,
                new == level,
            );
            self.set_armor_set_flag(index, crate::armor::ARMORSET_VETERAN + flag, new == level);
        }
        let Some(rules) = self.veterancy.clone() else {
            return;
        };
        // ActiveBody::onVeterancyLevelChanged: scale the maximum, preserving the ratio.
        let multiplier = rules.health[usize::from(new)] / rules.health[usize::from(old)];
        self.scale_max_health(index, multiplier);
        if rules.flags(old) != rules.flags(new) {
            self.on_weapon_bonus_change(index);
        }
    }
    /// `ActiveBody::setMaxHealth(max * multiplier, PRESERVE_RATIO)`.
    fn scale_max_health(&mut self, index: usize, multiplier: f32) {
        let o = self.objects[index].as_mut().unwrap();
        let previous_maximum = o.max_health;
        o.max_health *= multiplier;
        let maximum = o.max_health;
        let ratio = o.actor.health / previous_maximum;
        let delta = maximum * ratio - o.actor.health;
        o.actor.health = (o.actor.health + delta).clamp(0.0, maximum);
    }
    /// `Object::setReceivingDifficultyBonus` through
    /// `Player::friend_applyDifficultyBonusesForObject`: in a single-player game the
    /// controlling player's type and difficulty pick a maximum-health factor
    /// (ratio preserved; removing divides) and a SOLO_HUMAN_*/SOLO_AI_* weapon bonus
    /// condition. Elsewhere only the flag changes.
    pub(super) fn set_receiving_difficulty_bonus(&mut self, index: usize, receive: bool) {
        let o = self.objects[index].as_mut().unwrap();
        if o.difficulty_bonus == receive {
            return;
        }
        o.difficulty_bonus = receive;
        let player = o.actor.player;
        let Some(p) = self
            .players
            .as_ref()
            .filter(|r| r.single_player)
            .and_then(|r| r.player(player))
        else {
            return;
        };
        let (kind, difficulty) = (p.kind as usize, p.difficulty as usize);
        let Some(rules) = &self.veterancy else {
            return;
        };
        let (factor, bit) = (
            rules.solo_health[kind][difficulty],
            rules.solo_bits[kind][difficulty],
        );
        if factor != 1.0 {
            self.scale_max_health(index, if receive { factor } else { 1.0 / factor });
        }
        self.set_bonus_condition(index, bit, receive);
    }
    /// FiringTracker::shotFired: shooting at a FAERIE_FIRE victim sets
    /// TARGET_FAERIE_FIRE; any other shot (or a ground shot) clears it.
    pub(super) fn faerie_fire_shot(&mut self, index: usize, victim: Option<u32>) {
        let marked = victim
            .and_then(|v| self.object(v))
            .is_some_and(|v| v.status_damage.as_deref() == Some("FAERIE_FIRE"));
        let o = self.objects[index].as_mut().unwrap();
        if o.target_faerie_fire != marked {
            o.target_faerie_fire = marked;
            self.on_weapon_bonus_change(index);
        }
    }
    /// `StatusDamageHelper::doStatusDamage` from a STATUS hit of `amount` msec: a new
    /// status replaces the old one, the same one restarts its timer. Only FAERIE_FIRE
    /// has a ported reaction.
    pub(super) fn do_status_damage(&mut self, index: usize, status: &str, amount: f32) {
        if status != "FAERIE_FIRE" {
            let id = self.objects[index].as_ref().unwrap().actor.id;
            self.boundary(
                id,
                "damage: status damage other than FAERIE_FIRE not ported",
            );
        }
        // ConvertDurationFromMsecsToFrames, REAL_TO_INT_CEIL, then REAL_TO_INT_FLOOR.
        let frames = (amount * (30.0f32 / 1000.0)).ceil() as u32;
        let Some(slot) = self.objects[index]
            .as_ref()
            .unwrap()
            .modules
            .iter()
            .position(|m| matches!(m, ModuleData::StatusDamageHelper { .. }))
        else {
            return;
        };
        self.objects[index].as_mut().unwrap().status_damage = Some(status.into());
        if let Some(h) = self.module_handle(index, slot) {
            self.scheduler.set_wake_delay(h, self.tick, frames);
        }
    }
    /// `WeaponSet::weaponSetOnWeaponBonusChange`: each weapon between shots or
    /// reloading restarts its delay from now under the new rate of fire (an
    /// OUT_OF_AMMO weapon keeps waiting).
    pub(super) fn on_weapon_bonus_change(&mut self, index: usize) {
        let o = self.objects[index].as_ref().unwrap();
        let bonus = self.weapon_bonus(o, self.weapon_bonus_flags(index));
        let now = self.tick;
        let definition = o.weapons(&self.templates).cloned();
        let o = self.objects[index].as_mut().unwrap();
        for slot in 0..3 {
            let Some(d) = definition.as_ref().and_then(|d| d.slot(slot)) else {
                continue;
            };
            let (ready_at, reloading) = if slot == 0 {
                (&mut o.actor.ready_at, o.reloading)
            } else {
                (&mut o.slots[slot - 1].ready_at, o.slots[slot - 1].reloading)
            };
            if now < *ready_at && *ready_at != 0x7fff_ffff {
                let base = if reloading {
                    d.reload_frames
                } else {
                    d.delay_frames
                };
                let delay = real_to_int_floor(base as f32 / bonus.field(vet::RATE_OF_FIRE));
                *ready_at = now + delay as u32;
            }
        }
    }
}
