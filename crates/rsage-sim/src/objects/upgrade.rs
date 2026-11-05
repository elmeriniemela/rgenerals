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
    /// (affordable, offered by the producer's command set, queue room, player upgrade
    /// neither complete nor in production); whether it was queued.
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
        if !template.player {
            self.boundary(producer, "upgrade: object upgrades not ported");
            return false;
        }
        let money = self
            .construction
            .as_ref()
            .and_then(|c| c.report.players.get(&player))
            .map(|p| p.money);
        let state = self.player_upgrades.entry(player).or_default();
        if money.is_none_or(|m| (m as i64) < i64::from(template.cost))
            || !spec.upgrades.iter().any(|n| n == name)
            || queue
                .entries
                .iter()
                .any(|e| e.upgrade.as_deref() == Some(name))
            || state.completed.contains(name)
            || state.in_production.contains(name)
            || queue.entries.len() >= spec.max_queue as usize
        {
            return false;
        }
        state.in_production.insert(name.to_owned());
        self.construction
            .as_mut()
            .unwrap()
            .report
            .players
            .get_mut(&player)
            .unwrap()
            .money -= template.cost as u32;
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
    /// `Player::addUpgrade(COMPLETE)` then `Player::onUpgradeCompleted`.
    pub(super) fn complete_upgrade(&mut self, player: u32, name: &str) {
        if let Some(template) = self.retained.upgrades.get(name)
            && let Some(p) = self
                .construction
                .as_mut()
                .and_then(|c| c.report.players.get_mut(&player))
        {
            p.spent += template.cost as u32;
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
    /// `Object::updateUpgradeModules` with the player's completed upgrades.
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
        let Some(state) = self.player_upgrades.get(&o.actor.player) else {
            return;
        };
        let keys = state.completed.clone();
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
                Effect::Unported { .. } => {
                    self.boundary(id, "upgrade: module type not ported");
                }
            }
            self.objects[index].as_mut().unwrap().upgraded.push(slot);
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
