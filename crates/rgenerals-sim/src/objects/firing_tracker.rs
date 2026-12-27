//! `FiringTracker`: consecutive shots at one victim, the idle forced reload and the
//! continuous-fire spin-up (Gattling weapons). Enough shots in a row
//! (`ContinuousFireOne`, then `ContinuousFireTwo`) raise the CONTINUOUS_FIRE_MEAN and
//! then CONTINUOUS_FIRE_FAST weapon bonus; a pause longer than `ContinuousFireCoast`
//! past the next possible shot spins it down through CONTINUOUS_FIRE_SLOW for a second.
//! The looping fire sound is client side (the game client's sounds).
use super::*;
use crate::scheduler::{SLEEP_FOREVER, SLEEP_NONE};

const LOGICFRAMES_PER_SECOND: u32 = 30;

/// WEAPONBONUSCONDITION_CONTINUOUS_FIRE_MEAN / FAST.
const MEAN: u32 = 2;
const FAST: u32 = 3;
/// `continuous_fire` model states (MODELCONDITION_CONTINUOUS_FIRE_*).
const MODEL_SLOW: u8 = 1;
const MODEL_MEAN: u8 = 2;
const MODEL_FAST: u8 = 3;

impl World {
    fn continuous_bonus(&self, index: usize, bit: u32) -> bool {
        self.objects[index].as_ref().unwrap().bonus_condition & (1 << bit) != 0
    }
    /// `FiringTracker::shotFired` after `slot` fired at `victim` (None for a ground
    /// shot): the weapon's next shot frame is already set.
    pub(super) fn shot_fired(&mut self, index: usize, slot: usize, victim: Option<u32>) {
        let now = self.tick;
        self.faerie_fire_shot(index, victim);
        let o = self.objects[index].as_ref().unwrap();
        let Some(w) = o.weapons(&self.templates).and_then(|d| d.weapon(slot)) else {
            return;
        };
        let (auto_reload, [one, two], coast) = (
            w.auto_reload_when_idle,
            w.continuous_fire,
            w.continuous_fire_coast,
        );
        let next_shot = if slot == 0 {
            o.actor.ready_at
        } else {
            o.slots[slot - 1].ready_at
        };
        let o = self.objects[index].as_mut().unwrap();
        if victim == o.firing_victim {
            o.consecutive_shots += 1;
        } else if now < o.cooldown_at {
            // Switching targets within the coast keeps the spin.
            o.consecutive_shots += 1;
            o.firing_victim = victim;
        } else {
            (o.firing_victim, o.consecutive_shots) = (victim, 1);
        }
        // Each shot pushes back the idle forced reload.
        if auto_reload > 0 {
            o.force_reload_at = now + auto_reload;
        }
        o.cooldown_at = if coast != 0 { next_shot + coast } else { 0 };
        let shots = o.consecutive_shots as i64;
        if self.continuous_bonus(index, MEAN) {
            if shots < i64::from(one) {
                self.cool_down(index);
            } else if shots > i64::from(two) {
                self.speed_up(index);
            }
        } else if self.continuous_bonus(index, FAST) {
            if shots < i64::from(two) {
                self.cool_down(index);
            }
        } else if shots > i64::from(one) {
            self.speed_up(index);
        }
        let sleep = self.firing_tracker_sleep(index);
        self.wake_firing_tracker(index, sleep);
    }
    /// `FiringTracker::speedUp`: MEAN, then FAST with the VoiceRapidFire sound; the
    /// bonus flags are exclusive.
    fn speed_up(&mut self, index: usize) {
        if self.continuous_bonus(index, FAST) {
            return;
        }
        if self.continuous_bonus(index, MEAN) {
            let id = self.objects[index].as_ref().unwrap().actor.id;
            self.sound(id, SoundSource::PerUnit("VoiceRapidFire"), None, None);
            self.set_bonus_condition(index, FAST, true);
            self.set_bonus_condition(index, MEAN, false);
            self.objects[index].as_mut().unwrap().continuous_fire = MODEL_FAST;
        } else {
            self.set_bonus_condition(index, MEAN, true);
            self.set_bonus_condition(index, FAST, false);
            self.objects[index].as_mut().unwrap().continuous_fire = MODEL_MEAN;
        }
    }
    /// `FiringTracker::coolDown`: from a spin straight to SLOW (no bonus); from SLOW
    /// to rest, which stops the cooldown timer. Either way the count starts over.
    fn cool_down(&mut self, index: usize) {
        let spinning = self.continuous_bonus(index, FAST) || self.continuous_bonus(index, MEAN);
        self.set_bonus_condition(index, FAST, false);
        self.set_bonus_condition(index, MEAN, false);
        let o = self.objects[index].as_mut().unwrap();
        if spinning {
            o.continuous_fire = MODEL_SLOW;
        } else {
            o.continuous_fire = 0;
            o.cooldown_at = 0;
        }
        o.consecutive_shots = 0;
        o.firing_victim = None;
    }
    /// `FiringTracker::calcTimeToSleep`: until the nearest timer.
    fn firing_tracker_sleep(&self, index: usize) -> u32 {
        let o = self.objects[index].as_ref().unwrap();
        let now = self.tick;
        [o.cooldown_at, o.force_reload_at]
            .into_iter()
            .filter(|&t| t != 0)
            .map(|t| if t <= now { SLEEP_NONE } else { t - now })
            .min()
            .unwrap_or(SLEEP_FOREVER)
    }
    /// FiringTracker::shotFired's `setWakeFrame(calcTimeToSleep())`.
    fn wake_firing_tracker(&mut self, index: usize, delay: u32) {
        let o = self.objects[index].as_ref().unwrap();
        let Some(slot) = o
            .modules
            .iter()
            .position(|m| matches!(m, ModuleData::FiringTracker { .. }))
        else {
            return;
        };
        if let Some(h) = self.module_handle(index, slot) {
            self.scheduler.set_wake_delay(h, self.tick, delay);
        }
    }
    /// `FiringTracker::update`: after `AutoReloadWhenIdle` without a shot every weapon
    /// reloads at once (`reloadAllAmmo(TRUE)`); past the coast the spin cools down one
    /// step a second.
    pub(super) fn update_firing_tracker(&mut self, index: usize) -> u32 {
        let now = self.tick;
        let o = self.objects[index].as_ref().unwrap();
        if o.force_reload_at != 0 && now >= o.force_reload_at {
            self.reload_all_ammo(index);
            self.objects[index].as_mut().unwrap().force_reload_at = 0;
        }
        let o = self.objects[index].as_mut().unwrap();
        if o.cooldown_at != 0 && now > o.cooldown_at {
            o.cooldown_at = now + LOGICFRAMES_PER_SECOND;
            self.cool_down(index);
            return LOGICFRAMES_PER_SECOND;
        }
        self.firing_tracker_sleep(index)
    }
    /// MODELCONDITION_CONTINUOUS_FIRE_SLOW/MEAN/FAST.
    pub(super) fn continuous_fire_flag(o: &Object) -> Option<&'static str> {
        match o.continuous_fire {
            MODEL_SLOW => Some("CONTINUOUS_FIRE_SLOW"),
            MODEL_MEAN => Some("CONTINUOUS_FIRE_MEAN"),
            MODEL_FAST => Some("CONTINUOUS_FIRE_FAST"),
            _ => None,
        }
    }
}
