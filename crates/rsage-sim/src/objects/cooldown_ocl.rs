//! `FireOCLAfterWeaponCooldownUpdate`: after a run of consecutive shots from one weapon
//! slot ends, an ObjectCreationList whose lifetime grows with the firing time (the
//! Toxin Tractor's spray leaves a poison field). See
//! docs/ATTACK.md#weapon-cooldown-ocls.
use super::*;

/// `FireOCLAfterWeaponCooldownUpdateModuleData`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CooldownOclData {
    pub trigger: crate::upgrade::Trigger,
    pub ocl: Option<String>,
    /// WeaponSlot.
    pub slot: usize,
    /// MinShotsToCreateOCL.
    pub min_shots: u32,
    /// OCLLifetimePerSecond: lifetime milliseconds per second of firing.
    pub per_second: u32,
    /// OCLLifetimeMaxCap, in frames.
    pub max_frames: u32,
}

/// m_valid, m_consecutiveShots and m_startFrame.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct CooldownOcl {
    pub valid: bool,
    pub shots: u32,
    pub start: u32,
}

impl World {
    /// `FireOCLAfterWeaponCooldownUpdate::update`, every frame.
    pub(super) fn update_cooldown_ocl(
        &mut self,
        index: usize,
        slot: usize,
        data: &CooldownOclData,
    ) -> u32 {
        let now = self.tick;
        let o = self.objects[index].as_ref().unwrap();
        let mut state = o.cooldown_ocl.get(&slot).copied().unwrap_or_default();
        let current = o.current_slot.get();
        let weapons = o.weapons(&self.templates);
        let has_current = weapons.is_some_and(|d| d.has_slot(current));
        // The right slot is the current weapon.
        let mut valid = has_current && current == data.slot;
        let mut keys = o.object_upgrades.clone();
        if let Some(state) = self.player_upgrades.get(&o.actor.player) {
            keys.extend(state.completed.iter().cloned());
        }
        let known = |n: &str| self.retained.upgrades.contains_key(n);
        let mut may_fire = true;
        if valid && !data.trigger.test_conditions(&keys, known) {
            valid = false;
            may_fire = false;
        }
        let mut fire = false;
        if valid {
            let last = if current == 0 {
                o.last_shot
            } else {
                o.slots[current - 1].last_shot
            };
            if now > 0 && last == Some(now - 1) {
                state.shots += 1;
                if state.shots == 1 {
                    state.start = now;
                }
            } else if Self::slot_ready_at(o, current) < now && data.min_shots <= state.shots {
                // It could have fired but did not.
                fire = true;
            }
        } else if may_fire
            && weapons.is_some_and(|d| d.has_slot(data.slot))
            && data.min_shots <= state.shots
        {
            // It switched weapons or stopped firing.
            fire = true;
        }
        if fire {
            // fireOCL: (now - start) seconds times OCLLifetimePerSecond, capped.
            let seconds = (now - state.start) as f32 / 30.0 * (data.per_second as f32 * 0.001);
            let frames = ((seconds * 30.0) as u32).min(data.max_frames);
            let id = o.actor.id;
            if let Some(ocl) = &data.ocl {
                self.create_ocl_lifetime(ocl, id, frames);
            }
            state.shots = 0;
            state.start = 0;
        }
        if valid != state.valid {
            state = CooldownOcl {
                valid,
                ..Default::default()
            };
        }
        if let Some(o) = self.objects[index].as_mut() {
            o.cooldown_ocl.insert(slot, state);
        }
        SLEEP_NONE
    }
}
