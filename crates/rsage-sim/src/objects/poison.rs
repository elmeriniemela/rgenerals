//! `PoisonedBehavior`: a POISON hit repeats its damage as unresistable damage every
//! `PoisonDamageInterval` until `PoisonDuration` after the last dose; healing cures
//! it. See docs/OBJECTS.md#poison.
use super::*;

/// `m_poisonDamageFrame`, `m_poisonOverallStopFrame`, `m_poisonDamageAmount` and
/// `m_deathType` (zero frames: not poisoned).
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub(super) struct Poison {
    damage_frame: u32,
    stop_frame: u32,
    amount: f32,
    death: String,
}
impl Poison {
    /// `calcSleepTime`.
    fn sleep(&self, now: u32) -> u32 {
        if self.stop_frame == 0 || self.stop_frame == now {
            return SLEEP_FOREVER;
        }
        let frame = self.damage_frame.min(self.stop_frame);
        if frame > now { frame - now } else { SLEEP_NONE }
    }
}

impl World {
    fn poisoned_slots(&self, index: usize) -> Vec<(usize, u32, u32)> {
        let o = self.objects[index].as_ref().unwrap();
        o.modules
            .iter()
            .enumerate()
            .filter_map(|(slot, m)| match m {
                ModuleData::Poisoned {
                    interval, duration, ..
                } => Some((slot, *interval, *duration)),
                _ => None,
            })
            .collect()
    }
    /// `onDamage` with DAMAGE_POISON: `startPoisonedEffects` with the actual damage.
    pub(super) fn poison_on_damage(&mut self, index: usize, actual: f32, death: &str) {
        let now = self.tick;
        for (slot, interval, duration) in self.poisoned_slots(index) {
            let o = self.objects[index].as_mut().unwrap();
            let p = o.poison.entry(slot).or_default();
            p.amount = actual;
            p.stop_frame = now + duration;
            // A new dose does not postpone a running damage timer.
            p.damage_frame = if p.damage_frame != 0 {
                p.damage_frame.min(now + interval)
            } else {
                now + interval
            };
            p.death = death.to_owned();
            let sleep = p.sleep(now);
            if let Some(h) = self.module_handle(index, slot) {
                self.scheduler.set_wake_delay(h, now, sleep);
            }
        }
    }
    /// `onHealing`: `stopPoisonedEffects`.
    pub(super) fn poison_on_healing(&mut self, index: usize) {
        let now = self.tick;
        for (slot, ..) in self.poisoned_slots(index) {
            self.objects[index].as_mut().unwrap().poison.remove(&slot);
            if let Some(h) = self.module_handle(index, slot) {
                self.scheduler.set_wake_delay(h, now, SLEEP_FOREVER);
            }
        }
    }
    /// `PoisonedBehavior::update`.
    pub(super) fn update_poisoned(&mut self, index: usize, slot: usize) -> u32 {
        let now = self.tick;
        let o = self.objects[index].as_ref().unwrap();
        let id = o.actor.id;
        let ModuleData::Poisoned { interval, .. } = o.modules[slot] else {
            return SLEEP_FOREVER;
        };
        let Some(p) = o.poison.get(&slot).filter(|p| p.stop_frame != 0).cloned() else {
            return SLEEP_FOREVER;
        };
        if p.damage_frame != 0 && now >= p.damage_frame {
            // Unresistable, so that the dose does not poison again; no source.
            self.damage_from(
                id,
                0,
                p.amount,
                crate::damage_types::DamageType::Unresistable,
                &p.death,
            );
            if let Some(p) = self.objects[index].as_mut().unwrap().poison.get_mut(&slot) {
                p.damage_frame = now + interval;
            }
        }
        let o = self.objects[index].as_mut().unwrap();
        let dead = Self::effectively_dead(o);
        let Some(p) = o.poison.get_mut(&slot) else {
            return SLEEP_FOREVER;
        };
        // A poisoned corpse stays poisoned.
        if p.stop_frame != 0 && now >= p.stop_frame && !dead {
            o.poison.remove(&slot);
            return SLEEP_FOREVER;
        }
        p.sleep(now)
    }
}
