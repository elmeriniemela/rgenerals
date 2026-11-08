//! `SpyVisionSpecialPower` and `SpyVisionUpdate`: the CIA Intelligence power lets its
//! owner see through every enemy object's eyes for a while. See docs/PARTITION.md.
use super::*;

impl World {
    /// `SpyVisionUpdate::activateSpyVision`: zero lasts forever.
    pub(super) fn activate_spy_vision(&mut self, index: usize, duration: u32) {
        let now = self.tick;
        let o = self.objects[index].as_mut().unwrap();
        o.spy_deactivate = if duration == 0 {
            u32::MAX
        } else {
            now + duration
        };
        let player = o.actor.player;
        self.spy_activation(index, player, true);
        let slot = self.objects[index]
            .as_ref()
            .unwrap()
            .modules
            .iter()
            .position(|m| matches!(m, ModuleData::SpyVision { .. }));
        if let Some(h) = slot.and_then(|slot| self.module_handle(index, slot)) {
            let delay = if duration == 0 {
                SLEEP_FOREVER
            } else {
                duration
            };
            self.scheduler.set_wake_delay(h, now, delay);
        }
    }
    /// `SpyVisionUpdate::update`: the vision ends at its deactivate frame.
    pub(super) fn update_spy_vision(&mut self, index: usize) -> u32 {
        let o = self.objects[index].as_ref().unwrap();
        if o.spy_active && o.spy_deactivate <= self.tick {
            let player = o.actor.player;
            self.spy_activation(index, player, false);
            self.objects[index].as_mut().unwrap().spy_deactivate = 0;
        }
        SLEEP_FOREVER
    }
    /// `SpyVisionUpdate::onDelete`.
    pub(super) fn spy_vision_deleted(&mut self, index: usize) {
        let o = self.objects[index].as_ref().unwrap();
        if o.spy_active {
            let player = o.actor.player;
            self.spy_activation(index, player, false);
        }
    }
    /// `doActivationWork`: every enemy player's `setUnitsVisionSpied` over the objects
    /// existing now, so objects made later are never spied, and a later deactivation
    /// drives their counts negative (original behavior).
    fn spy_activation(&mut self, index: usize, by: u32, setting: bool) {
        let o = self.objects[index].as_ref().unwrap();
        let kinds = o.modules.iter().find_map(|m| match m {
            ModuleData::SpyVision { kinds, .. } => Some(kinds.clone()),
            _ => None,
        });
        let Some(kinds) = kinds else { return };
        let targets: Vec<u32> = self
            .objects()
            .filter(|t| {
                let template = &self.templates[t.template];
                relationship_enemies(by, t.actor.player)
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
        self.objects[index].as_mut().unwrap().spy_active = setting;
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
