//! `AutoHealBehavior`: self, radius and whole-player healing pulses. Activation is an
//! UpgradeMux (`StartsActive` or a completed trigger upgrade). See docs/TRANSPORT.md.
use super::*;

/// `AutoHealBehaviorModuleData`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AutoHealData {
    pub starts_active: bool,
    pub single_burst: bool,
    pub healing_amount: i32,
    /// HealingDelay in frames.
    pub healing_delay: u32,
    pub start_healing_delay: u32,
    pub radius: f32,
    /// KindOf (any of) and ForbiddenKindOf names.
    pub kind_of: Vec<String>,
    pub forbidden: Vec<String>,
    pub affects_whole_player: bool,
    pub skip_self: bool,
    pub trigger: crate::upgrade::Trigger,
}

/// `AutoFindHealingUpdateModuleData`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AutoFindHealingData {
    /// ScanRate in frames.
    pub scan_frames: u32,
    pub scan_range: f32,
    pub never_heal: f32,
    pub always_heal: f32,
}

impl World {
    /// `AutoFindHealingUpdate::update`: every ScanRate frames a computer player's idle
    /// unit at or below NeverHeal of its health gets healed at the closest HEAL_PAD in
    /// ScanRange, whoever owns it (`canGetHealedAt` then refuses others' pads). The
    /// AlwaysHeal test sits after an early return in the original, so it never acts.
    pub(super) fn update_auto_find_healing(
        &mut self,
        index: usize,
        data: &AutoFindHealingData,
    ) -> u32 {
        let o = self.objects[index].as_ref().unwrap();
        let computer = self
            .players
            .as_ref()
            .and_then(|p| p.player(o.actor.player))
            .is_some_and(|p| p.kind == crate::players::Kind::Computer);
        if !computer {
            return SLEEP_NONE;
        }
        let o = self.objects[index].as_mut().unwrap();
        if o.heal_scan > 0 {
            o.heal_scan -= 1;
            return SLEEP_NONE;
        }
        o.heal_scan = data.scan_frames;
        let (id, position) = (o.actor.id, o.position);
        if !o.has_body
            || o.actor.health > o.max_health * data.never_heal
            || !o.ai.as_ref().is_some_and(|a| a.is_idle())
        {
            return SLEEP_NONE;
        }
        let Some(partition) = self.partition.as_ref() else {
            return SLEEP_NONE;
        };
        let mut pads = partition.in_range(position, data.scan_range, |other| {
            let o = self.object(other)?;
            self.templates[o.template].is_kind_of("HEAL_PAD").then(|| {
                let (dx, dy) = (o.position[0] - position[0], o.position[1] - position[1]);
                dx * dx + dy * dy
            })
        });
        // The iterator lists the last encountered first; the first closest wins.
        pads.reverse();
        let mut best: Option<(u32, f32)> = None;
        for (pad, d) in pads {
            if best.is_none_or(|(_, b)| d < b) {
                best = Some((pad, d));
            }
        }
        if let Some((pad, _)) = best {
            self.get_healed(id, pad, CommandSource::Ai);
        }
        SLEEP_NONE
    }
    /// `isUpgradeActive`: given at creation (`giveSelfUpgrade`) or by an upgrade.
    fn auto_heal_active(&self, index: usize, slot: usize, data: &AutoHealData) -> bool {
        data.starts_active
            || self.objects[index]
                .as_ref()
                .unwrap()
                .upgraded
                .contains(&slot)
    }
    pub(super) fn module_handle(&self, index: usize, slot: usize) -> Option<Handle> {
        let o = self.objects[index].as_ref()?;
        o.handles
            .iter()
            .copied()
            .find(|&h| self.module_refs[h].slot == slot)
    }
    /// `AutoHealBehavior::upgradeImplementation`: wake at once.
    pub(super) fn activate_auto_heal(&mut self, index: usize, slot: usize) {
        if let Some(h) = self.module_handle(index, slot) {
            self.scheduler.set_wake_delay(h, self.tick, SLEEP_NONE);
        }
    }
    /// `AutoHealBehavior::update` (UPDATE_SLEEP caps a delay at forever).
    pub(super) fn update_auto_heal(&mut self, index: usize, slot: usize) -> u32 {
        self.auto_heal_pulse(index, slot).min(SLEEP_FOREVER)
    }
    fn auto_heal_pulse(&mut self, index: usize, slot: usize) -> u32 {
        let ModuleData::AutoHeal { data, .. } =
            self.objects[index].as_ref().unwrap().modules[slot].clone()
        else {
            unreachable!()
        };
        let o = self.objects[index].as_ref().unwrap();
        let (id, position) = (o.actor.id, o.position);
        if !self.auto_heal_active(index, slot, &data) || Self::effectively_dead(o) || o.heal_stopped
        {
            return SLEEP_FOREVER;
        }
        let amount = data.healing_amount as f32;
        if data.affects_whole_player {
            self.boundary(id, "healing: whole-player auto heal not ported");
            return data.healing_delay;
        }
        if data.radius == 0.0 {
            let o = self.objects[index].as_ref().unwrap();
            if o.actor.health < o.max_health {
                self.heal(index, amount, id);
                self.objects[index]
                    .as_mut()
                    .unwrap()
                    .heal_soonest
                    .insert(slot, self.tick + data.healing_delay);
                return data.healing_delay;
            }
            return SLEEP_FOREVER;
        }
        // Allies, alive, in 2D center range; the iterator lists
        // the last encountered first.
        let Some(partition) = self.partition.as_ref() else {
            self.boundary(id, "healing: radius scan needs the partition");
            return data.healing_delay;
        };
        let mut targets = partition.in_range(position, data.radius, |other| {
            let o = self.object(other)?;
            let (dx, dy) = (o.position[0] - position[0], o.position[1] - position[1]);
            Some(dx * dx + dy * dy)
        });
        targets.reverse();
        for (other, _) in targets {
            let Some(o) = self.object(other) else {
                continue;
            };
            if !self.allied(self.object(id).unwrap(), o) || Self::effectively_dead(o) || !o.has_body
            {
                continue;
            }
            if o.actor.health >= o.max_health {
                continue;
            }
            let t = &self.templates[o.template];
            if !data.kind_of.iter().any(|k| t.is_kind_of(k))
                || data.forbidden.iter().any(|k| t.is_kind_of(k))
            {
                continue;
            }
            if data.skip_self && other == id {
                continue;
            }
            // pulseHealObject: attemptHealingFromSoleBenefactor.
            self.heal_from_sole_benefactor(other, id, amount, data.healing_delay);
            self.objects[index]
                .as_mut()
                .unwrap()
                .heal_soonest
                .insert(slot, self.tick + data.healing_delay);
        }
        if data.single_burst {
            SLEEP_FOREVER
        } else {
            data.healing_delay
        }
    }
    /// `AutoHealBehavior::onDamage`: a self-healing module wakes after damage.
    pub(super) fn auto_heal_on_damage(&mut self, index: usize) {
        let slots: Vec<(usize, AutoHealData)> = self.objects[index]
            .as_ref()
            .unwrap()
            .modules
            .iter()
            .enumerate()
            .filter_map(|(slot, m)| match m {
                ModuleData::AutoHeal { data, .. } if data.radius == 0.0 => {
                    Some((slot, data.clone()))
                }
                _ => None,
            })
            .collect();
        if self.objects[index].as_ref().unwrap().heal_stopped {
            return;
        }
        for (slot, data) in slots {
            if !self.auto_heal_active(index, slot, &data) {
                continue;
            }
            let Some(h) = self.module_handle(index, slot) else {
                continue;
            };
            let soonest = self.objects[index]
                .as_ref()
                .unwrap()
                .heal_soonest
                .get(&slot)
                .copied()
                .unwrap_or(0);
            if data.start_healing_delay > 0 {
                self.scheduler
                    .set_wake_delay(h, self.tick, data.start_healing_delay);
            } else if self.tick > soonest {
                self.scheduler.set_wake_delay(h, self.tick, SLEEP_NONE);
            }
        }
    }
    /// `ActiveBody::attemptHealing` (HEALING damage through the armor).
    pub(super) fn heal(&mut self, index: usize, amount: f32, source: u32) {
        let o = self.objects[index].as_ref().unwrap();
        let armor = o.armor(&self.templates);
        let healing = armor.map_or(amount, |a| {
            a.adjust_damage(crate::damage_types::DamageType::Healing, amount)
        });
        let now = self.tick;
        // "Special case for bridges, cause the system now things they're dead."
        let t = &self.templates[o.template];
        let bridge = t.is_kind_of("BRIDGE") || t.is_kind_of("BRIDGE_TOWER");
        let o = self.objects[index].as_mut().unwrap();
        if (bridge || !Self::effectively_dead(o)) && healing > 0.0 {
            let before = o.actor.health;
            o.actor.health = (o.actor.health + healing).min(o.max_health);
            o.last_damage_source = Some(source);
            o.last_damage_type = Some(crate::damage_types::DamageType::Healing);
            o.last_damage_frame = now;
            o.last_damage_cleared.set(false);
            o.last_healing_frame = now;
            let maximum = o.max_health;
            if o.actor.health > before {
                self.poison_on_healing(index);
                // MinefieldBehavior::onHealing.
                self.mine_on_damage(index, crate::damage_types::DamageType::Healing, source);
                self.landmark_on_healing(index, source, amount);
            }
            self.body_state_changed(index, before, maximum);
        }
    }
}
