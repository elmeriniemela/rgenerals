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
        let o = self.objects[index].as_ref().unwrap();
        (data.starts_active && !o.heal_undone.contains(&slot)) || o.upgraded.contains(&slot)
    }
    /// `AutoHealBehavior::undoUpgrade` on the object's first AutoHealBehavior:
    /// `m_soonestHealFrame = 0` and the upgrade no longer executed, so a trigger
    /// upgrade may execute it again at the next `updateUpgradeModules`.
    pub(super) fn undo_auto_heal_upgrade(&mut self, index: usize) {
        let o = self.objects[index].as_mut().unwrap();
        let Some((slot, starts_active)) = o.modules.iter().enumerate().find_map(|(i, m)| match m {
            ModuleData::AutoHeal { data, .. } => Some((i, data.starts_active)),
            _ => None,
        }) else {
            return;
        };
        o.heal_soonest.remove(&slot);
        o.upgraded.retain(|&s| s != slot);
        if starts_active && !o.heal_undone.contains(&slot) {
            o.heal_undone.push(slot);
        }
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
            // checkForAutoHeal over the owner's objects: alive, on the map, of the
            // kinds, not full; then pulseHealObject on each.
            let player = o.actor.player;
            let targets: Vec<u32> = self
                .objects()
                .filter(|t| {
                    let kind = &self.templates[t.template];
                    t.actor.player == player
                        && !Self::effectively_dead(t)
                        && !self.off_map(t.position)
                        && !(data.skip_self && t.actor.id == id)
                        && data.kind_of.iter().any(|k| kind.is_kind_of(k))
                        && !data.forbidden.iter().any(|k| kind.is_kind_of(k))
                        && t.has_body
                        && t.actor.health < t.max_health
                })
                .map(|t| t.actor.id)
                .collect();
            for target in targets {
                if data.radius == 0.0 {
                    let i = self.index(target).unwrap();
                    self.heal(i, amount, id);
                } else {
                    self.heal_from_sole_benefactor(target, id, amount, data.healing_delay);
                }
                self.objects[index]
                    .as_mut()
                    .unwrap()
                    .heal_soonest
                    .insert(slot, self.tick + data.healing_delay);
            }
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
        // Allies, alive, on the same side of the map edge (PartitionFilterSameMapStatus),
        // in 2D center range; the iterator lists the last encountered first.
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
            let me = self.object(id).unwrap();
            if !self.allied(me, o)
                || Self::effectively_dead(o)
                || !o.has_body
                || self.off_map(o.position) != self.off_map(me.position)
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
            if data.single_burst
                && let Some(o) = self.object(other)
            {
                let mut position = o.position;
                position[2] += self.object_height(other).unwrap_or(0.0);
                self.notices.push(Notice::HealedBurst {
                    object: other,
                    position,
                });
            }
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Source-derived AutoHealBehavior with AffectsWholePlayer: each pulse heals every
    /// damaged living object of the owner of the kinds at once (radius 0), leaves
    /// other players and healthy objects alone, then sleeps HealingDelay.
    #[test]
    fn whole_player_auto_heal_pulses_every_damaged_owned_object() {
        let module = |data, interfaces| ModuleSpec {
            data,
            interfaces,
            phase: Phase::Normal,
            construct: vec![],
            created: vec![],
            helper: false,
        };
        let body = || {
            module(
                ModuleData::ActiveBody {
                    tag: "body".into(),
                    max_health: 180.0,
                    initial_health: 180.0,
                    hive: vec![],
                    swallow: vec![],
                    subdual: None,
                    life: Default::default(),
                },
                MODULEINTERFACE_BODY,
            )
        };
        let heal = AutoHealData {
            starts_active: true,
            single_burst: false,
            healing_amount: 10,
            healing_delay: 30,
            start_healing_delay: 0,
            radius: 0.0,
            kind_of: vec!["VEHICLE".into()],
            forbidden: vec![],
            affects_whole_player: true,
            skip_self: false,
            trigger: Default::default(),
        };
        let templates = vec![
            ThingTemplate {
                name: "Hospital".into(),
                kind_of: vec!["STRUCTURE".into()],
                modules: vec![
                    body(),
                    module(
                        ModuleData::AutoHeal {
                            tag: "heal".into(),
                            data: heal,
                        },
                        MODULEINTERFACE_UPDATE,
                    ),
                ],
                ..Default::default()
            },
            ThingTemplate {
                name: "Tank".into(),
                kind_of: vec!["VEHICLE".into()],
                modules: vec![body()],
                ..Default::default()
            },
        ];
        let setup = |id, player, unit: &str| Setup {
            id: Some(id),
            player,
            unit: unit.into(),
            position: [10.0 * id as f32, 0.0, 0.0],
            angle: 0.0,
            aim_inputs: AimInputs {
                relative_angle: 0.0,
                aim_delta: 0.0,
                preventing_aim: false,
            },
            module_tags: None,
            team: None,
        };
        let s = Scenario {
            schema_version: 2,
            rules: crate::RULES.into(),
            seed: 1,
            tick_limit: 10,
            objects: vec![
                setup(1, 2, "Hospital"),
                setup(2, 2, "Tank"),
                setup(3, 3, "Tank"),
                setup(4, 2, "Tank"),
            ],
            ..Default::default()
        };
        let mut w = World::new(&s, templates.into()).unwrap();
        for id in [1, 2, 3] {
            let i = w.index(id).unwrap();
            w.objects[i].as_mut().unwrap().actor.health = 100.0;
        }
        let i = w.index(1).unwrap();
        assert_eq!(w.update_auto_heal(i, 1), 30);
        let health = |w: &World, id| w.object(id).unwrap().actor.health;
        assert_eq!(health(&w, 2), 110.0, "the owner's damaged tank heals");
        assert_eq!(health(&w, 3), 100.0, "another player's tank does not");
        assert_eq!(health(&w, 4), 180.0, "a healthy tank stays full");
        assert_eq!(health(&w, 1), 100.0, "the structure is not of the kinds");
    }
}
