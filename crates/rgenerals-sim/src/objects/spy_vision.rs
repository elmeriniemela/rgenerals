//! `SpyVisionSpecialPower` and `SpyVisionUpdate`: the CIA Intelligence power lets its
//! owner see through every enemy object's eyes for a while, and China's Satellite
//! Hack upgrades do it on their own timers. See docs/PARTITION.md.
use super::*;

/// One SpyVisionUpdate's m_currentlyActive, m_deactivateFrame and
/// m_resetTimersNextUpdate.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Spy {
    pub active: bool,
    pub deactivate: u32,
    pub reset: bool,
}

impl World {
    fn spy_mut(&mut self, index: usize, slot: usize) -> &mut Spy {
        self.objects[index]
            .as_mut()
            .unwrap()
            .spy
            .entry(slot)
            .or_default()
    }
    fn spy_self_powered(&self, index: usize, slot: usize) -> Option<[u32; 2]> {
        match self.objects[index].as_ref()?.modules.get(slot)? {
            ModuleData::SpyVision { self_powered, .. } => *self_powered,
            _ => None,
        }
    }
    /// `SpyVisionSpecialPower` finds the first SpyVisionUpdate (`findUpdateModule`).
    pub(super) fn activate_spy_vision(&mut self, index: usize, duration: u32) {
        let slot = self.objects[index]
            .as_ref()
            .unwrap()
            .modules
            .iter()
            .position(|m| matches!(m, ModuleData::SpyVision { .. }));
        if let Some(slot) = slot {
            self.activate_spy_slot(index, slot, duration);
        }
    }
    /// `SpyVisionUpdate::activateSpyVision`: zero lasts forever.
    fn activate_spy_slot(&mut self, index: usize, slot: usize, duration: u32) {
        let now = self.tick;
        self.spy_mut(index, slot).deactivate = if duration == 0 {
            u32::MAX
        } else {
            now + duration
        };
        let player = self.objects[index].as_ref().unwrap().actor.player;
        self.spy_activation(index, slot, player, true);
        if let Some(h) = self.module_handle(index, slot) {
            let delay = if duration == 0 {
                SLEEP_FOREVER
            } else {
                duration
            };
            self.scheduler.set_wake_delay(h, now, delay);
        }
    }
    /// `SpyVisionUpdate::update`: the vision ends at its deactivate frame; a
    /// SelfPowered one switches itself back on after SelfPoweredInterval. After a
    /// disabled edge the timers restart: no interval means on for good.
    pub(super) fn update_spy_vision(&mut self, index: usize, slot: usize) -> u32 {
        let now = self.tick;
        let self_powered = self.spy_self_powered(index, slot);
        let player = self.objects[index].as_ref().unwrap().actor.player;
        if std::mem::take(&mut self.spy_mut(index, slot).reset)
            && let Some([_, interval]) = self_powered
        {
            if interval == 0 {
                self.spy_activation(index, slot, player, true);
                return SLEEP_FOREVER;
            }
            return interval;
        }
        let spy = *self.spy_mut(index, slot);
        if spy.active && spy.deactivate <= now {
            self.spy_activation(index, slot, player, false);
            self.spy_mut(index, slot).deactivate = 0;
        } else if !spy.active
            && let Some([duration, _]) = self_powered
        {
            self.spy_activation(index, slot, player, true);
            self.spy_mut(index, slot).deactivate = if duration == 0 {
                u32::MAX
            } else {
                now + duration
            };
        }
        match self_powered {
            // UPDATE_SLEEP of the current phase.
            Some([duration, interval]) => {
                let sleep = if self.spy_mut(index, slot).active {
                    duration
                } else {
                    interval
                };
                sleep.max(SLEEP_NONE)
            }
            None => SLEEP_FOREVER,
        }
    }
    /// `SpyVisionUpdate::upgradeImplementation`: NeedsUpgrade activates for
    /// SelfPoweredDuration (zero: for good).
    pub(super) fn spy_vision_upgraded(&mut self, index: usize, slot: usize) {
        let duration = self.spy_self_powered(index, slot).map_or(0, |[d, _]| d);
        self.activate_spy_slot(index, slot, duration);
    }
    fn spy_slots(&self, index: usize) -> Vec<usize> {
        let o = self.objects[index].as_ref().unwrap();
        (0..o.modules.len())
            .filter(|&slot| matches!(o.modules[slot], ModuleData::SpyVision { .. }))
            .collect()
    }
    /// `SpyVisionUpdate::onDisabledEdge`: disabled for good, or enabled now.
    pub(super) fn spy_vision_disabled_edge(&mut self, index: usize, disabled: bool) {
        self.spy_vision_disabled_until(index, if disabled { u32::MAX } else { 0 });
    }
    /// `SpyVisionUpdate::setDisabledUntilFrame`: a later frame ends the vision and
    /// sleeps until it; either way the timers restart on the next update.
    pub(super) fn spy_vision_disabled_until(&mut self, index: usize, frame: u32) {
        let (player, now) = (
            self.objects[index].as_ref().unwrap().actor.player,
            self.tick,
        );
        for slot in self.spy_slots(index) {
            if frame > now && self.spy_mut(index, slot).active {
                self.spy_activation(index, slot, player, false);
            }
            self.spy_mut(index, slot).reset = true;
            if let Some(h) = self.module_handle(index, slot) {
                let delay = match frame {
                    u32::MAX => SLEEP_FOREVER,
                    f if f > now => f - now,
                    _ => SLEEP_NONE,
                };
                self.scheduler.set_wake_delay(h, now, delay);
            }
        }
    }
    /// `SpyVisionUpdate::onDelete`.
    pub(super) fn spy_vision_deleted(&mut self, index: usize) {
        let player = self.objects[index].as_ref().unwrap().actor.player;
        for slot in self.spy_slots(index) {
            if self.spy_mut(index, slot).active {
                self.spy_activation(index, slot, player, false);
            }
        }
    }
    /// `doActivationWork`: every enemy player's `setUnitsVisionSpied` over the objects
    /// existing now, so objects made later are never spied, and a later deactivation
    /// drives their counts negative (original behavior).
    fn spy_activation(&mut self, index: usize, slot: usize, by: u32, setting: bool) {
        let ModuleData::SpyVision { kinds, .. } =
            &self.objects[index].as_ref().unwrap().modules[slot]
        else {
            return;
        };
        let kinds = kinds.clone();
        let targets: Vec<u32> = self
            .objects()
            .filter(|t| {
                let template = &self.templates[t.template];
                // playerToSetFor->getRelationship(player->getDefaultTeam()).
                self.player_team_relationship(by, t.actor.player)
                    == crate::players::Relationship::Enemies
                    && match &kinds {
                        None => !template.kind_of.is_empty(),
                        Some(k) => k.iter().any(|k| template.is_kind_of(k)),
                    }
            })
            .map(|t| t.actor.id)
            .collect();
        for id in targets {
            self.set_vision_spied(id, setting, by);
        }
        self.spy_mut(index, slot).active = setting;
    }
    /// `Object::setVisionSpied`: an edge of the count relooks.
    fn set_vision_spied(&mut self, id: u32, setting: bool, by: u32) {
        let Some(index) = self.index(id) else { return };
        let count = self.objects[index]
            .as_mut()
            .unwrap()
            .vision_spied
            .entry(by)
            .or_insert(0);
        *count += if setting { 1 } else { -1 };
        if *count == i32::from(setting) {
            self.handle_shroud(id);
        }
    }
}
