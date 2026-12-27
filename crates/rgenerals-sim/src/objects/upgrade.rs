//! Upgrades: `MSG_QUEUE_UPGRADE` / `MSG_CANCEL_UPGRADE`, the production entry that
//! researches one, `Player::addUpgrade` completion and the upgrade modules a player's
//! objects run (`Object::updateUpgradeModules`). See docs/UPGRADES.md.
use super::*;
use crate::production as prod;
use crate::upgrade::{Effect, PlayerState, Template};

impl World {
    /// Prepare the stock `Upgrade` definitions once, before simulation.
    pub fn enable_upgrades(&mut self, templates: Vec<Template>) -> Result<(), String> {
        if self.tick != 0 || !self.retained.upgrades.is_empty() {
            return Err("upgrades must be prepared once before simulation".into());
        }
        let mut identity = Crc::default();
        identity.update(&self.config_crc.to_le_bytes());
        identity.update(b"upgrades-v1");
        identity.update(&serde_json::to_vec(&templates).map_err(|e| e.to_string())?);
        self.config_crc = identity.value();
        self.retained.upgrades =
            Arc::new(templates.into_iter().map(|t| (t.name.clone(), t)).collect());
        // The scenario's objects were created before the definitions were known.
        for index in 0..self.objects.len() {
            if self.objects[index].is_some() {
                self.update_upgrade_modules(index);
            }
        }
        Ok(())
    }
    /// `Object::hasUpgrade` for object-level upgrades.
    pub fn object_has_upgrade(&self, id: u32, upgrade: &str) -> bool {
        self.object(id)
            .is_some_and(|o| o.object_upgrades.contains(upgrade))
    }
    /// Persistent `SubObjectsUpgrade` requests, in original insertion order; true hides.
    /// Upgrade removal resets its trigger, but does not undo drawable overrides.
    pub fn subobject_visibility(&self, id: u32) -> &[(String, bool)] {
        self.object(id)
            .map_or(&[], |o| o.subobject_visibility.as_slice())
    }
    pub fn upgrades_of(&self, player: u32) -> Option<&PlayerState> {
        self.player_upgrades.get(&player)
    }
    pub(super) fn hash_upgrades(&self) -> Vec<u32> {
        let mut words = vec![];
        for (&player, state) in &self.player_upgrades {
            words.push(player);
            for set in [&state.completed, &state.in_production] {
                words.push(set.len() as u32);
                for name in set {
                    words.extend(name.bytes().map(u32::from));
                }
            }
        }
        words
    }
    /// `ProductionUpdate::queueUpgrade` behind `AIGroup::queueUpgrade`'s checks
    /// (a player upgrade affordable and neither complete nor in production; an object
    /// upgrade not yet owned and affecting one of the producer's upgrade modules;
    /// offered by the command set, queue room); whether it was queued.
    pub(super) fn queue_upgrade(&mut self, producer: u32, name: &str) -> bool {
        let Some(template) = self.retained.upgrades.get(name).cloned() else {
            return false;
        };
        let Some(o) = self.object(producer) else {
            return false;
        };
        let (player, ptemplate) = (o.actor.player, o.template);
        let Some(system) = &self.production else {
            return false;
        };
        let Some(spec) = &system.specs[ptemplate] else {
            return false; // no ProductionUpdate interface
        };
        let Some(queue) = system.queues.get(&producer) else {
            return false;
        };
        if !template.player
            && (self.objects[self.index(producer).unwrap()]
                .as_ref()
                .unwrap()
                .object_upgrades
                .contains(name)
                || !self.affected_by_upgrade(producer, name))
        {
            return false;
        }
        let money = self
            .construction
            .as_ref()
            .and_then(|c| c.report.players.get(&player))
            .map(|p| p.money);
        let state = self.player_upgrades.entry(player).or_default();
        let Some(money) = money else {
            return false;
        };
        if (template.player && (money as i64) < i64::from(template.cost))
            || queue
                .entries
                .iter()
                .any(|e| e.upgrade.as_deref() == Some(name))
            || !spec.upgrades.iter().any(|n| n == name)
            || (template.player
                && (state.completed.contains(name) || state.in_production.contains(name)))
            || queue.entries.len() >= spec.max_queue as usize
        {
            return false;
        }
        if template.player {
            state.in_production.insert(name.to_owned());
        }
        // Money::withdraw takes at most what the player has.
        let p = self
            .construction
            .as_mut()
            .unwrap()
            .report
            .players
            .get_mut(&player)
            .unwrap();
        p.money -= (template.cost as u32).min(p.money);
        self.production
            .as_mut()
            .unwrap()
            .queues
            .get_mut(&producer)
            .unwrap()
            .entries
            .push(prod::Entry {
                exit_door: prod::DOOR_NONE_AVAILABLE,
                id: u32::MAX,
                template: 0,
                percent: 0.0,
                frames: 0,
                total: 1,
                produced: 0,
                upgrade: Some(name.to_owned()),
            });
        true
    }
    /// `ProductionUpdate::cancelUpgrade`: refund, drop the entry and the in-production mark.
    pub(super) fn cancel_upgrade(&mut self, player: u32, producer: u32, name: &str) {
        let Some(template) = self.retained.upgrades.get(name).cloned() else {
            return;
        };
        if self
            .object(producer)
            .is_none_or(|o| o.actor.player != player)
        {
            return;
        }
        if template.player
            && !self
                .player_upgrades
                .get(&player)
                .is_some_and(|s| s.in_production.contains(name))
        {
            return;
        }
        let Some(queue) = self
            .production
            .as_mut()
            .and_then(|s| s.queues.get_mut(&producer))
        else {
            return;
        };
        let Some(at) = queue
            .entries
            .iter()
            .position(|e| e.upgrade.as_deref() == Some(name))
        else {
            return;
        };
        queue.entries.remove(at);
        if let Some(p) = self
            .construction
            .as_mut()
            .and_then(|c| c.report.players.get_mut(&player))
        {
            p.money = p.money.wrapping_add(template.cost as u32);
        }
        if template.cost > 0 {
            self.academy_income(player);
        }
        if let Some(state) = self.player_upgrades.get_mut(&player) {
            state.in_production.remove(name);
        }
    }
    /// `cancelUpgrade`'s money and in-production bookkeeping for a dropped entry.
    pub(super) fn refund_upgrade(&mut self, player: u32, name: &str) {
        let Some(template) = self.retained.upgrades.get(name).cloned() else {
            return;
        };
        if let Some(p) = self
            .construction
            .as_mut()
            .and_then(|c| c.report.players.get_mut(&player))
        {
            p.money = p.money.wrapping_add(template.cost as u32);
        }
        if template.cost > 0 {
            self.academy_income(player);
        }
        if let Some(state) = self.player_upgrades.get_mut(&player) {
            state.in_production.remove(name);
        }
    }
    /// A finished research (`PRODUCTION_UPGRADE` in `ProductionUpdate::update`):
    /// `Player::addUpgrade(COMPLETE)` then `Player::onUpgradeCompleted`, or
    /// `Object::giveUpgrade` on the producer for an OBJECT upgrade.
    pub(super) fn complete_upgrade(&mut self, player: u32, producer: u32, name: &str) {
        let Some(template) = self.retained.upgrades.get(name) else {
            return;
        };
        if let Some(p) = self
            .construction
            .as_mut()
            .and_then(|c| c.report.players.get_mut(&player))
        {
            p.spent += template.cost as u32;
        }
        self.grant_upgrade(player, producer, name);
        self.academy_upgrade(player, name, false);
    }
    /// `Player::addUpgrade(COMPLETE)` or `Object::giveUpgrade`.
    /// `ReplaceObjectUpgrade::upgradeImplementation`: the object leaves the pathfind
    /// map and is destroyed; the replacement joins its team with its transform, runs
    /// its create modules' onBuildComplete (SupplyCenterCreate, SpecialPowerCreate;
    /// GrantUpgradeCreate and LockWeaponCreate already ran for an object created
    /// built) and counts as a completed structure (`onStructureConstructionComplete`:
    /// power, score and the AI player's notification).
    fn replace_object(&mut self, index: usize, object: &str) {
        let o = self.objects[index].as_ref().unwrap();
        let (id, player, position, angle) = (o.actor.id, o.actor.player, o.position, o.angle);
        let (team, instance) = (o.team, o.team_instance);
        // Cell occupation is a flag: removing the old footprint first keeps the
        // replacement's cells when the old object is finally destroyed.
        self.classify_footprint(index, false);
        self.queue_destroy(id);
        let Some(new) = self.new_payload_object(object, player, position, angle) else {
            return;
        };
        let j = self.index(new).unwrap();
        if let Some(prototype) = team
            && self.players.is_some()
        {
            self.join_team(j, prototype);
            self.objects[j]
                .as_mut()
                .unwrap()
                .set_team_instance(instance, &mut self.team_joins);
        }
        if self.supply_enabled {
            if let Err(note) = self.attach_dock(j) {
                self.boundary(new, note);
            }
            self.supply_build_complete(new);
        }
        self.special_power_build_complete(j);
        let template = self.objects[j].as_ref().unwrap().template;
        if let Some(c) = &mut self.construction
            && let Some(p) = c.report.players.get_mut(&player)
        {
            let energy = c.specs[template].energy;
            if energy > 0 {
                p.production += energy;
            } else {
                p.consumption -= energy;
            }
            let brown_out = p.production < p.consumption;
            if energy != 0 {
                self.power_brown_out(player, brown_out);
            }
        }
        self.score_structure_complete(new, false);
        self.ai_structure_produced(new);
    }
    pub(super) fn grant_upgrade(&mut self, player: u32, producer: u32, name: &str) {
        let Some(template) = self.retained.upgrades.get(name) else {
            return;
        };
        let object_upgrade = !template.player;
        if object_upgrade {
            if let Some(index) = self.index(producer) {
                let o = self.objects[index].as_mut().unwrap();
                o.object_upgrades.insert(name.to_owned());
                self.update_upgrade_modules(index);
            }
            return;
        }
        let state = self.player_upgrades.entry(player).or_default();
        state.in_production.remove(name);
        state.completed.insert(name.to_owned());
        let owned: Vec<usize> = (0..self.objects.len())
            .filter(|&i| {
                self.objects[i]
                    .as_ref()
                    .is_some_and(|o| o.actor.player == player)
            })
            .collect();
        for index in owned {
            self.update_upgrade_modules(index);
        }
    }
    /// `Object::affectedByUpgrade`: one of the object's upgrade modules would fire with
    /// the player's and object's completed upgrades plus `name`.
    pub fn affected_by_upgrade(&self, id: u32, name: &str) -> bool {
        let Some(o) = self.object(id) else {
            return false;
        };
        let mut keys = o.object_upgrades.clone();
        if let Some(state) = self.player_upgrades.get(&o.actor.player) {
            keys.extend(state.completed.iter().cloned());
        }
        keys.insert(name.to_owned());
        let known = |n: &str| self.retained.upgrades.contains_key(n);
        o.modules.iter().any(|m| match m {
            ModuleData::Upgrade { trigger, .. } => trigger.would_upgrade(&keys, known),
            ModuleData::AutoHeal { data, .. } => data.trigger.would_upgrade(&keys, known),
            ModuleData::Countermeasures { data, .. } => data.trigger.would_upgrade(&keys, known),
            ModuleData::GenerateMinefield { data, .. } => data.trigger.would_upgrade(&keys, known),
            ModuleData::SpyVision {
                needs_upgrade: Some(trigger),
                ..
            } => trigger.would_upgrade(&keys, known),
            _ => false,
        })
    }
    /// `Object::updateUpgradeModules` with the player's and the object's completed
    /// upgrades.
    pub(super) fn update_upgrade_modules(&mut self, index: usize) {
        let o = self.objects[index].as_ref().unwrap();
        let id = o.actor.id;
        if self
            .construction
            .as_ref()
            .and_then(|c| c.report.sites.get(&id))
            .is_some_and(|s| s.under_construction)
            || self.pending_destroy.contains(&id)
        {
            return;
        }
        let mut keys = o.object_upgrades.clone();
        if let Some(state) = self.player_upgrades.get(&o.actor.player) {
            keys.extend(state.completed.iter().cloned());
        }
        let slots: Vec<usize> =
            o.modules
                .iter()
                .enumerate()
                .filter_map(|(slot, m)| {
                    let upgrade = match m {
                        ModuleData::Upgrade { .. } | ModuleData::GrantUpgrade { .. } => true,
                        // StartsActive modules gave themselves their upgrade at creation.
                        ModuleData::AutoHeal { data, .. } => !data.starts_active,
                        ModuleData::Countermeasures { .. }
                        | ModuleData::GenerateMinefield { .. } => true,
                        ModuleData::SpyVision { needs_upgrade, .. } => needs_upgrade.is_some(),
                        _ => false,
                    };
                    (upgrade && !o.upgraded.contains(&slot)).then_some(slot)
                })
                .collect();
        for slot in slots {
            // A granted upgrade reran this object's modules.
            if self.objects[index]
                .as_ref()
                .unwrap()
                .upgraded
                .contains(&slot)
            {
                continue;
            }
            if let ModuleData::GrantUpgrade { upgrade, .. } =
                self.objects[index].as_ref().unwrap().modules[slot].clone()
            {
                // Scenario objects are created before the definitions are known.
                if !self.retained.upgrades.contains_key(&upgrade) {
                    continue;
                }
                self.objects[index].as_mut().unwrap().upgraded.push(slot);
                let player = self.objects[index].as_ref().unwrap().actor.player;
                self.grant_upgrade(player, id, &upgrade);
                // GrantUpgradeCreate::onCreate records an object created built;
                // onBuildComplete (a constructed one) does not.
                let constructed = self
                    .construction
                    .as_ref()
                    .is_some_and(|c| c.report.sites.contains_key(&id));
                if !constructed {
                    self.academy_upgrade(player, &upgrade, true);
                }
                continue;
            }
            if let ModuleData::AutoHeal { data, .. } =
                &self.objects[index].as_ref().unwrap().modules[slot]
            {
                let known = |n: &str| self.retained.upgrades.contains_key(n);
                if data.trigger.would_upgrade(&keys, known) {
                    self.objects[index].as_mut().unwrap().upgraded.push(slot);
                    self.activate_auto_heal(index, slot);
                }
                continue;
            }
            if let ModuleData::Countermeasures { data, .. } =
                &self.objects[index].as_ref().unwrap().modules[slot]
            {
                let known = |n: &str| self.retained.upgrades.contains_key(n);
                if data.trigger.would_upgrade(&keys, known) {
                    self.objects[index].as_mut().unwrap().upgraded.push(slot);
                    self.activate_countermeasures(index, slot);
                }
                continue;
            }
            if let ModuleData::SpyVision {
                needs_upgrade: Some(trigger),
                ..
            } = &self.objects[index].as_ref().unwrap().modules[slot]
            {
                let known = |n: &str| self.retained.upgrades.contains_key(n);
                if trigger.would_upgrade(&keys, known) {
                    self.objects[index].as_mut().unwrap().upgraded.push(slot);
                    self.spy_vision_upgraded(index, slot);
                }
                continue;
            }
            if let ModuleData::GenerateMinefield { data, .. } =
                &self.objects[index].as_ref().unwrap().modules[slot]
            {
                let known = |n: &str| self.retained.upgrades.contains_key(n);
                if data.trigger.would_upgrade(&keys, known) {
                    self.objects[index].as_mut().unwrap().upgraded.push(slot);
                    self.minefield_upgraded(index);
                }
                continue;
            }
            let ModuleData::Upgrade {
                trigger, effect, ..
            } = self.objects[index].as_ref().unwrap().modules[slot].clone()
            else {
                continue;
            };
            let known = |n: &str| self.retained.upgrades.contains_key(n);
            if !trigger.would_upgrade(&keys, known) {
                continue;
            }
            self.remove_object_upgrades(index, &trigger.removes);
            match effect {
                Effect::MaxHealth { add, change } => self.add_max_health(index, add, change),
                Effect::ExperienceScalar { add } => {
                    self.objects[index].as_mut().unwrap().experience_scalar += add;
                }
                Effect::PowerPlant => {
                    self.add_power_bonus(index, 1);
                    self.extend_rods(index, true);
                }
                Effect::WeaponSet => self.set_weapon_set_flag(
                    index,
                    crate::weapon_set::WEAPONSET_PLAYER_UPGRADE,
                    true,
                ),
                Effect::ArmorSet => {
                    self.set_armor_set_flag(index, crate::armor::ARMORSET_PLAYER_UPGRADE, true);
                    if trigger
                        .triggered_by
                        .iter()
                        .any(|t| t == "Upgrade_AmericaChemicalSuits")
                    {
                        self.objects[index].as_mut().unwrap().decal_mark =
                            Some(DecalMark::ChemSuit);
                    }
                }
                Effect::ObjectCreation { ocl } => {
                    self.create_ocl(&ocl, id);
                }
                Effect::UnpausePower { power } => {
                    let now = self.tick;
                    let o = self.objects[index].as_mut().unwrap();
                    for t in o.special_powers.iter_mut().filter(|t| t.power == power) {
                        t.pause(false, now, 0.0);
                    }
                }
                Effect::CommandSet {
                    set,
                    trigger_alt,
                    set_alt,
                } => {
                    let alt = trigger_alt.is_some_and(|t| keys.contains(&t));
                    let o = self.objects[index].as_mut().unwrap();
                    o.command_set_override = Some(match set_alt {
                        Some(set_alt) if alt => set_alt,
                        _ => set,
                    });
                }
                Effect::WeaponBonus => {
                    self.set_bonus_condition(index, super::bonus::PLAYER_UPGRADE, true);
                }
                Effect::Stealth => self.stealth_upgrade(index),
                Effect::LocomotorSet => self.upgrade_locomotor(index),
                Effect::GrantScience { science } => {
                    let player = self.objects[index].as_ref().unwrap().actor.player;
                    self.grant_science(player, &science);
                }
                Effect::PassengersFire => {
                    self.objects[index]
                        .as_mut()
                        .unwrap()
                        .passengers_fire_upgrade = true;
                }
                Effect::ReplaceObject { object } => {
                    self.objects[index].as_mut().unwrap().upgraded.push(slot);
                    self.replace_object(index, &object);
                    return;
                }
                Effect::SubObjects { show, hide } => {
                    for (names, hidden) in [(show, false), (hide, true)] {
                        for name in names.into_iter().filter(|n| !n.is_empty()) {
                            self.show_sub_object(index, &name, !hidden);
                        }
                    }
                }
                Effect::ModelCondition { flag } => {
                    let flags = &mut self.objects[index].as_mut().unwrap().upgrade_conditions;
                    if !flag.is_empty() && !flags.contains(&flag) {
                        flags.push(flag);
                    }
                }
                // RadarUpdate::extendRadar: RADAR_EXTENDING until the frame after
                // m_extendDoneFrame, then RADAR_UPGRADED.
                Effect::Radar {
                    extend_time: Some(time),
                    ..
                } => {
                    let done = self.tick + time as u32;
                    self.objects[index].as_mut().unwrap().radar_extend = Some(done);
                }
                // Read from the living objects (`has_radar`, `build_cost`).
                Effect::Radar { .. } | Effect::CostModifier { .. } => {}
                Effect::StatusBits { set, clear } => {
                    for (names, on) in [(set, true), (clear, false)] {
                        for name in names {
                            match name.as_str() {
                                "REPULSOR" => self.set_repulsor(index, on),
                                "HIJACKED" => {
                                    self.objects[index].as_mut().unwrap().hijacked = on;
                                }
                                other => {
                                    let note = format!("upgrade: status {other} is not tracked");
                                    self.boundary(id, note);
                                }
                            }
                        }
                    }
                }
                Effect::ActiveShroud { range } => self.set_shroud_clearing_range(id, range),
                Effect::Unported { name } => {
                    let note = format!("upgrade: {name} is not ported");
                    self.boundary(id, note);
                }
            }
            self.objects[index].as_mut().unwrap().upgraded.push(slot);
        }
    }
    /// `Object::setWeaponSetFlag` (`on`) / `clearWeaponSetFlag`, then
    /// `WeaponSet::updateWeaponSet`.
    pub(super) fn set_weapon_set_flag(&mut self, index: usize, flag: u32, on: bool) {
        let o = self.objects[index].as_mut().unwrap();
        if on {
            o.weapon_set_flags |= 1 << flag;
        } else {
            o.weapon_set_flags &= !(1 << flag);
        }
        self.update_weapon_set(index);
    }
    /// `WeaponSet::updateWeaponSet`: a different best set releases every weapon lock
    /// (unless it shares them), returns to PRIMARY and starts its weapons with full
    /// clips.
    pub(super) fn update_weapon_set(&mut self, index: usize) {
        let o = self.objects[index].as_ref().unwrap();
        let template = &self.templates[o.template];
        let set = template.weapon_set(o.weapon_set_flags);
        if set.is_none() || set == o.weapon_set {
            return;
        }
        let id = o.actor.id;
        let spec = &template.weapon_sets[set.unwrap()];
        let shared = spec
            .definitions
            .as_ref()
            .is_some_and(|d| d.weapon_lock_shared);
        let clip = spec
            .definitions
            .as_ref()
            .and_then(|d| d.weapon(0))
            .map(|w| w.clip_size);
        let lead = spec.definitions.as_ref().map_or(0, |d| d.lead_slot());
        let slots = SlotState::loaded(spec.definitions.as_ref());
        let unported = spec.unported.clone();
        let o = self.objects[index].as_mut().unwrap();
        o.weapon_set = set;
        if !shared {
            o.weapon_lock = None;
            o.current_slot.set(lead);
        }
        o.slots = slots;
        // ClipSize 0 is an unlimited clip.
        o.actor.ammo = match clip {
            Some(0) => i32::MAX as u32,
            Some(clip) => clip,
            None => 0,
        };
        if let Some(why) = unported {
            self.boundary(id, format!("weapon set: {why}"));
        }
    }
    /// `BodyModule::setArmorSetFlag` / `clearArmorSetFlag`; the armor follows at once
    /// (`validateArmorAndDamageFX`).
    pub(super) fn set_armor_set_flag(&mut self, index: usize, flag: u32, on: bool) {
        let o = self.objects[index].as_mut().unwrap();
        if on {
            o.armor_set_flags |= 1 << flag;
        } else {
            o.armor_set_flags &= !(1 << flag);
        }
        let set = self.templates[o.template].armor_set(o.armor_set_flags);
        if let Some(s) = set
            && set != o.armor_set
        {
            o.armor_set = set;
            let (id, template) = (o.actor.id, o.template);
            if let Some(why) = self.templates[template].armor_sets[s].unported.clone() {
                self.boundary(id, format!("armor set: {why}"));
            }
        }
    }
    /// `Player::addPowerBonus` (`sign` 1) or `removePowerBonus` (-1): production changes
    /// by the template's EnergyBonus, then `onPowerBrownOutChange`. Rod extension is
    /// presentation only.
    pub(super) fn add_power_bonus(&mut self, index: usize, sign: i32) {
        let o = self.objects[index].as_ref().unwrap();
        let (player, template) = (o.actor.player, o.template);
        self.player_power_bonus(player, template, sign);
    }
    /// `addPowerBonus`/`removePowerBonus` on `player` for a plant of `template`.
    fn player_power_bonus(&mut self, player: u32, template: usize, sign: i32) {
        let Some(c) = &mut self.construction else {
            return;
        };
        let bonus = c.specs[template].energy_bonus;
        let Some(p) = c.report.players.get_mut(&player) else {
            return;
        };
        p.production += sign * bonus;
        let brown_out = p.production < p.consumption;
        self.power_brown_out(player, brown_out);
    }
    /// A PowerPlantUpgrade of the object has run (`isAlreadyUpgraded`).
    fn power_plant_upgraded(&self, index: usize) -> bool {
        let o = self.objects[index].as_ref().unwrap();
        o.upgraded.iter().any(|&slot| {
            matches!(
                o.modules[slot],
                ModuleData::Upgrade {
                    effect: Effect::PowerPlant,
                    ..
                }
            )
        })
    }
    /// `PowerPlantUpgrade::onDelete`: an upgraded plant's bonus leaves with it.
    pub(super) fn remove_power_bonus(&mut self, index: usize) {
        if self.power_plant_upgraded(index) {
            self.add_power_bonus(index, -1);
        }
    }
    /// `PowerPlantUpgrade::onCapture`: an upgraded plant that is not disabled takes its
    /// bonus from the old owner to the new one.
    pub(super) fn capture_power_bonus(&mut self, index: usize, old: u32, new: u32) {
        let o = self.objects[index].as_ref().unwrap();
        if !self.power_plant_upgraded(index) || o.disabled(self.tick) {
            return;
        }
        let template = o.template;
        self.player_power_bonus(old, template, -1);
        self.player_power_bonus(new, template, 1);
    }
    /// `FireWeaponWhenDeadBehavior::onDie`: `isUpgradeActive` and no conflicting upgrade.
    pub(super) fn death_weapon_active(
        &self,
        index: usize,
        starts_active: bool,
        trigger: &crate::upgrade::Trigger,
    ) -> bool {
        let o = self.objects[index].as_ref().unwrap();
        let mut keys = o.object_upgrades.clone();
        if let Some(state) = self.player_upgrades.get(&o.actor.player) {
            keys.extend(state.completed.iter().cloned());
        }
        if trigger.conflicts_with.iter().any(|c| keys.contains(c)) {
            return false;
        }
        let known = |n: &str| self.retained.upgrades.contains_key(n);
        starts_active || trigger.would_upgrade(&keys, known)
    }
    /// `Object::removeUpgrade`: forget them; modules they activated may fire again
    /// (`UpgradeMux::resetUpgrade`).
    pub(super) fn remove_object_upgrades(&mut self, index: usize, names: &[String]) {
        for name in names {
            let o = self.objects[index].as_mut().unwrap();
            o.object_upgrades.remove(name);
            let modules = &o.modules;
            o.upgraded.retain(|&slot| match &modules[slot] {
                ModuleData::Upgrade { trigger, .. } => !trigger.triggered_by.contains(name),
                _ => true,
            });
        }
    }
    /// `Player::hasRadar`: `m_radarCount`, the living fired RadarUpgrades of enabled
    /// objects (`Object::onDisabledEdge` takes a disabled object's away), unless a
    /// brown-out set `m_radarDisabled` and none of them is disable-proof.
    pub fn has_radar(&self, player: u32) -> bool {
        let now = self.tick;
        let (mut count, mut proof) = (false, false);
        for o in self.objects() {
            if o.actor.player != player || Self::effectively_dead(o) || o.disabled(now) {
                continue;
            }
            for &slot in &o.upgraded {
                if let ModuleData::Upgrade {
                    effect: Effect::Radar { disable_proof, .. },
                    ..
                } = o.modules[slot]
                {
                    count = true;
                    proof |= disable_proof;
                }
            }
        }
        let disabled = self
            .construction
            .as_ref()
            .and_then(|c| c.report.players.get(&player))
            .is_some_and(|p| p.radar_disabled);
        count && (proof || !disabled)
    }
    /// `ThingTemplate::calcCostToBuild`: `BuildCost` under the player's living
    /// CostModifierUpgrades.
    pub(super) fn build_cost(&self, player: u32, template: usize) -> u32 {
        let Some(c) = &self.construction else {
            return 0;
        };
        let t = &self.templates[template];
        // Player::addKindOfProductionCostChange reference-counts an equal KindOf and
        // percent, so a second oil refinery adds no further discount;
        // getProductionCostChangeBasedOnKindOf multiplies the distinct entries.
        let mut changes: Vec<(&[String], f32)> = vec![];
        for o in self.objects() {
            if o.actor.player != player {
                continue;
            }
            for &slot in &o.upgraded {
                if let ModuleData::Upgrade {
                    effect: Effect::CostModifier { kinds, percent },
                    ..
                } = &o.modules[slot]
                    && !changes
                        .iter()
                        .any(|(k, p)| *k == kinds.as_slice() && *p == *percent)
                {
                    changes.push((kinds, *percent));
                }
            }
        }
        let factor = changes
            .iter()
            .filter(|(kinds, _)| kinds.iter().all(|k| t.is_kind_of(k)))
            .fold(1.0f32, |factor, (_, percent)| factor * (1.0 + percent));
        (c.specs[template].cost as f32 * factor) as u32
    }
    /// The command set an upgrade switched this object to.
    pub fn command_set_override(&self, id: u32) -> Option<&str> {
        // getCommandSetString ignores an empty override.
        (self.object(id)?.command_set_override.as_deref()).filter(|s| !s.is_empty())
    }
    /// `ActiveBody::setMaxHealth(max + add, change)`.
    /// `Drawable::showSubObject`: a repeated name is updated in place, preserving
    /// hierarchy-operation order across requests.
    pub(super) fn show_sub_object(&mut self, index: usize, name: &str, show: bool) {
        let visibility = &mut self.objects[index].as_mut().unwrap().subobject_visibility;
        if let Some((_, hidden)) = visibility
            .iter_mut()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
        {
            *hidden = !show;
        } else {
            visibility.push((name.to_ascii_lowercase(), !show));
        }
    }
    fn add_max_health(&mut self, index: usize, add: f32, change: u8) {
        let maximum = self.objects[index].as_ref().unwrap().max_health + add;
        self.set_max_health(index, maximum, change);
    }
    /// `ActiveBody::setMaxHealth` with a MaxHealthChangeType (0 same current health,
    /// 1 preserve ratio, 2 add current health too, 3 fully heal), clipped to the new cap.
    pub(super) fn set_max_health(&mut self, index: usize, maximum: f32, change: u8) {
        let o = self.objects[index].as_mut().unwrap();
        let previous = o.max_health;
        o.max_health = maximum;
        o.initial_health = Some(maximum);
        let mut health = o.actor.health;
        match change {
            1 => health += maximum * (health / previous) - health,
            2 => health += maximum - previous,
            3 => health += maximum - health,
            _ => {}
        }
        if health > maximum {
            health = maximum;
        }
        o.actor.health = health;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::upgrade::Trigger;

    /// Source-derived Drawable::showSubObject ordering and UpgradeMux::resetUpgrade.
    /// Removing the trigger never reverses the already applied drawable requests.
    #[test]
    fn subobject_overrides_replace_names_in_place_and_survive_upgrade_removal() {
        let scenario = Scenario {
            schema_version: 2,
            rules: crate::RULES.into(),
            tick_limit: 1,
            objects: vec![Setup {
                id: Some(1),
                player: 1,
                unit: "body".into(),
                position: [100.0, 100.0, 0.0],
                angle: 0.0,
                module_tags: None,
                team: None,
                aim_inputs: AimInputs {
                    relative_angle: 0.0,
                    aim_delta: 0.0,
                    preventing_aim: false,
                },
            }],
            ..Default::default()
        };
        let module = |name: &str, show: &[&str], hide: &[&str]| ModuleSpec {
            data: ModuleData::Upgrade {
                tag: name.into(),
                trigger: Trigger {
                    triggered_by: vec![name.into()],
                    ..Default::default()
                },
                effect: Effect::SubObjects {
                    show: show.iter().map(|n| (*n).into()).collect(),
                    hide: hide.iter().map(|n| (*n).into()).collect(),
                },
            },
            interfaces: 0x80,
            phase: Phase::Normal,
            construct: vec![],
            created: vec![],
            helper: false,
        };
        let template = ThingTemplate {
            name: "body".into(),
            modules: vec![
                module("first", &["PARENT", "child", ""], &["parent"]),
                module("second", &["Parent"], &["CHILD"]),
            ],
            ..Default::default()
        };
        let mut world = World::new(&scenario, vec![template].into()).unwrap();
        world
            .enable_upgrades(
                ["first", "second"]
                    .into_iter()
                    .map(|name| Template {
                        name: name.into(),
                        seconds: 0.0,
                        cost: 0,
                        player: false,
                        academy_radar: false,
                    })
                    .collect(),
            )
            .unwrap();
        world.grant_upgrade(1, 1, "first");
        assert_eq!(
            world.subobject_visibility(1),
            [("parent".into(), true), ("child".into(), false)]
        );
        world.grant_upgrade(1, 1, "second");
        assert_eq!(
            world.subobject_visibility(1),
            [("parent".into(), false), ("child".into(), true)]
        );
        let index = world.index(1).unwrap();
        world.remove_object_upgrades(index, &["first".into()]);
        assert_eq!(
            world.subobject_visibility(1),
            [("parent".into(), false), ("child".into(), true)]
        );
        world.grant_upgrade(1, 1, "first");
        assert_eq!(
            world.subobject_visibility(1),
            [("parent".into(), true), ("child".into(), false)]
        );
    }
}
