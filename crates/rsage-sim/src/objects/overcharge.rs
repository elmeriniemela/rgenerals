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
        self.objects[index].as_mut().unwrap().overcharge = enable;
        if let Some(h) = self.module_handle(index, slot) {
            let delay = if enable { SLEEP_NONE } else { SLEEP_FOREVER };
            self.scheduler.set_wake_delay(h, self.tick, delay);
        }
    }
    /// `OverchargeBehavior::update`: PENALTY damage of the drain per frame; below the
    /// floor it switches itself off (the exhausted message and radar event are
    /// presentation).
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
