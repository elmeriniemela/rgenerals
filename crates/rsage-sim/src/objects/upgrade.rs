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
        Ok(())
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
        let object_upgrade = !template.player;
        if let Some(p) = self
            .construction
            .as_mut()
            .and_then(|c| c.report.players.get_mut(&player))
        {
            p.spent += template.cost as u32;
        }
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
    pub(super) fn affected_by_upgrade(&self, id: u32, name: &str) -> bool {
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
        let slots: Vec<usize> = o
            .modules
            .iter()
            .enumerate()
            .filter_map(|(slot, m)| {
                let upgrade = match m {
                    ModuleData::Upgrade { .. } => true,
                    // StartsActive modules gave themselves their upgrade at creation.
                    ModuleData::AutoHeal { data, .. } => !data.starts_active,
                    _ => false,
                };
                (upgrade && !o.upgraded.contains(&slot)).then_some(slot)
            })
            .collect();
        for slot in slots {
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
            if !trigger.removes.is_empty() {
                self.boundary(id, "upgrade: RemovesUpgrades not ported");
            }
            match effect {
                Effect::MaxHealth { add, change } => self.add_max_health(index, add, change),
                Effect::ExperienceScalar { add } => {
                    self.objects[index].as_mut().unwrap().experience_scalar += add;
                }
                Effect::PowerPlant => self.add_power_bonus(index, 1),
                Effect::SetVariant { bit } => self.take_set_variant(index, bit),
                Effect::ObjectCreation { ocl } => self.create_ocl(&ocl, id),
                Effect::UnpausePower { power } => {
                    let now = self.tick;
                    let o = self.objects[index].as_mut().unwrap();
                    for t in o.special_powers.iter_mut().filter(|t| t.power == power) {
                        t.pause(false, now);
                    }
                }
                Effect::Unported { .. } => {
                    self.boundary(id, "upgrade: module type not ported");
                }
            }
            self.objects[index].as_mut().unwrap().upgraded.push(slot);
        }
    }
    /// `Object::setWeaponSetFlag` / `setArmorSetFlag(PLAYER_UPGRADE)`: the same-named
    /// template with that set takes over, its clip full.
    fn take_set_variant(&mut self, index: usize, bit: usize) {
        let o = self.objects[index].as_ref().unwrap();
        let current = &self.templates[o.template];
        let bits = current.variant_bits | bit;
        let Some(&(_, variant)) = current.variants.iter().find(|&&(b, _)| b == bits) else {
            return;
        };
        let clip = self.templates[variant]
            .definitions
            .as_ref()
            .map(|d| d.clip_size);
        let o = self.objects[index].as_mut().unwrap();
        o.template = variant;
        if let Some(clip) = clip {
            o.actor.ammo = clip;
        }
    }
    /// `Player::addPowerBonus` (`sign` 1) or `removePowerBonus` (-1): production changes
    /// by the template's EnergyBonus, then `onPowerBrownOutChange`. Rod extension is
    /// presentation only.
    pub(super) fn add_power_bonus(&mut self, index: usize, sign: i32) {
        let o = self.objects[index].as_ref().unwrap();
        let (player, template) = (o.actor.player, o.template);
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
    /// `PowerPlantUpgrade::onDelete`: an upgraded plant's bonus leaves with it.
    pub(super) fn remove_power_bonus(&mut self, index: usize) {
        let o = self.objects[index].as_ref().unwrap();
        let upgraded = o.upgraded.iter().any(|&slot| {
            matches!(
                o.modules[slot],
                ModuleData::Upgrade {
                    effect: Effect::PowerPlant,
                    ..
                }
            )
        });
        if upgraded {
            self.add_power_bonus(index, -1);
        }
    }
    /// `ActiveBody::setMaxHealth(max + add, change)`.
    fn add_max_health(&mut self, index: usize, add: f32, change: u8) {
        let o = self.objects[index].as_mut().unwrap();
        let previous = o.max_health;
        o.max_health += add;
        let maximum = o.max_health;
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
