//! `OverchargeBehavior`: a toggled reactor gives its owner the template's EnergyBonus
//! and drains its own health. See docs/UPGRADES.md#overcharge.
use super::*;

/// `OverchargeBehaviorModuleData`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OverchargeData {
    /// HealthPercentToDrainPerSecond (a fraction of maximum health).
    pub drain: f32,
    /// NotAllowedWhenHealthBelowPercent (a fraction).
    pub floor: f32,
}

impl World {
    fn overcharge_slot(&self, index: usize) -> Option<(usize, OverchargeData)> {
        let o = self.objects[index].as_ref()?;
        o.modules.iter().enumerate().find_map(|(slot, m)| match m {
            ModuleData::Overcharge { data, .. } => Some((slot, *data)),
            _ => None,
        })
    }
    /// `OverchargeBehaviorInterface::isOverchargeActive` (None without the module).
    pub fn overcharge_active(&self, id: u32) -> Option<bool> {
        let index = self.index(id)?;
        self.overcharge_slot(index)?;
        Some(self.objects[index].as_ref()?.overcharge)
    }
    /// `AIGroup::groupToggleOvercharge` -> `OverchargeBehavior::toggle`.
    pub(super) fn toggle_overcharge(&mut self, id: u32) {
        let Some(index) = self.index(id) else { return };
        let active = self.objects[index].as_ref().unwrap().overcharge;
        self.enable_overcharge(index, !active);
    }
    /// `OverchargeBehavior::enable`: the power bonus comes and goes with the state, and
    /// the module wakes every frame while on. Extending the rods is presentation.
    fn enable_overcharge(&mut self, index: usize, enable: bool) {
        let Some((slot, _)) = self.overcharge_slot(index) else {
            return;
        };
        if self.objects[index].as_ref().unwrap().overcharge == enable {
            return;
        }
        self.add_power_bonus(index, if enable { 1 } else { -1 });
        // The rods follow, "for purpose of maintaining proper model condition".
        self.extend_rods(index, enable);
        self.objects[index].as_mut().unwrap().overcharge = enable;
        if let Some(h) = self.module_handle(index, slot) {
            let delay = if enable { SLEEP_NONE } else { SLEEP_FOREVER };
            self.scheduler.set_wake_delay(h, self.tick, delay);
        }
    }
    /// `OverchargeBehavior::update`: PENALTY damage of the drain per frame; below the
    /// floor it switches itself off and tells its owner it is exhausted.
    pub(super) fn update_overcharge(&mut self, index: usize, data: &OverchargeData) -> u32 {
        let o = self.objects[index].as_ref().unwrap();
        if o.overcharge {
            let id = o.actor.id;
            // LOGICFRAMES_PER_SECOND is 30.
            let amount = o.max_health * data.drain / 30.0;
            self.damage_from(
                id,
                id,
                amount,
                crate::damage_types::DamageType::Penalty,
                "NORMAL",
            );
            let Some(index) = self.index(id) else {
                return SLEEP_NONE;
            };
            let o = self.objects[index].as_ref().unwrap();
            if o.actor.health < o.max_health * data.floor {
                self.enable_overcharge(index, false);
                self.notices.push(Notice::Information {
                    object: id,
                    label: "GUI:OverchargeExhausted",
                });
            }
        }
        SLEEP_NONE
    }
    /// `OverchargeBehavior::onDelete`.
    pub(super) fn overcharge_deleted(&mut self, index: usize) {
        if self.objects[index].as_ref().unwrap().overcharge {
            self.add_power_bonus(index, -1);
            self.objects[index].as_mut().unwrap().overcharge = false;
        }
    }
    /// Overcharging, for the CHECK_LIKE button and `Object::onDisabledEdge`.
    pub fn overcharging(&self, id: u32) -> bool {
        self.object(id).is_some_and(|o| o.overcharge)
    }
}
/// `PowerPlantUpdate`: the drawable's POWER_PLANT_UPGRADING then UPGRADED conditions.
impl World {
    /// `PowerPlantUpdate::extendRods` of each of the object's power plant updates:
    /// extending sets UPGRADING and wakes after RodsExtendTime; retracting clears
    /// both conditions at once.
    pub(super) fn extend_rods(&mut self, index: usize, extend: bool) {
        let Some(o) = self.objects[index].as_ref() else {
            return;
        };
        let slots: Vec<(usize, u32)> = (o.modules.iter().enumerate())
            .filter_map(|(slot, m)| match m {
                ModuleData::PowerPlant { extend, .. } => Some((slot, *extend)),
                _ => None,
            })
            .collect();
        for (slot, time) in slots {
            let o = self.objects[index].as_mut().unwrap();
            let delay = if extend {
                if o.rods_extended {
                    continue;
                }
                o.conditions.power_plant_upgrading = true;
                o.rods_extended = true;
                time
            } else {
                o.conditions.power_plant_upgrading = false;
                o.conditions.power_plant_upgraded = false;
                o.rods_extended = false;
                SLEEP_FOREVER
            };
            if let Some(h) = self.module_handle(index, slot) {
                self.scheduler.set_wake_delay(h, self.tick, delay);
            }
        }
    }
    /// `PowerPlantUpdate::update`: UPGRADING becomes UPGRADED.
    pub(super) fn update_power_plant(&mut self, index: usize) -> u32 {
        let o = self.objects[index].as_mut().unwrap();
        // The constructor sleeps forever: only extendRods wakes the update.
        if !o.rods_extended {
            return SLEEP_FOREVER;
        }
        o.conditions.power_plant_upgrading = false;
        o.conditions.power_plant_upgraded = true;
        o.rods_extended = true;
        SLEEP_FOREVER
    }
}
