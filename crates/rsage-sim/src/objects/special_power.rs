//! Special power readiness: `SpecialPowerModule` construction, `onSpecialPowerCreation`,
//! `isReady`/`getReadyFrame`, the Player's shared timers and
//! `SpecialPowerStore::canUseSpecialPower`. Firing a power is not ported. See
//! docs/SCRIPTS.md#special-power-readiness.
use super::*;
use crate::special_power::{Spec, Template, Timer};

impl World {
    /// Prepare the stock `SpecialPower` definitions and each template's special power
    /// modules once, before simulation.
    pub fn enable_special_powers(
        &mut self,
        templates: Vec<Template>,
        specs: Vec<Spec>,
    ) -> Result<(), String> {
        if self.tick != 0 || !self.retained.special_powers.is_empty() {
            return Err("special powers must be prepared once before simulation".into());
        }
        if specs.len() != self.templates.len() {
            return Err("special power specs must cover every template".into());
        }
        let mut identity = Crc::default();
        identity.update(&self.config_crc.to_le_bytes());
        identity.update(b"special-powers-v1");
        identity.update(&serde_json::to_vec(&(&templates, &specs)).map_err(|e| e.to_string())?);
        self.config_crc = identity.value();
        self.retained.special_powers =
            Arc::new(templates.into_iter().map(|t| (t.name.clone(), t)).collect());
        self.retained.special_power_specs = specs.into();
        Ok(())
    }
    /// The SpecialPowerModule constructors: a pre-built object starts each non-shared
    /// recharge; StartsPaused modules pause. Construction sites reset the recharge.
    pub(super) fn create_special_powers(&mut self, index: usize) {
        let template = self.objects[index].as_ref().unwrap().template;
        let Some(spec) = self.retained.special_power_specs.get(template) else {
            return;
        };
        let now = self.tick;
        let mut timers = vec![];
        for (power, starts_paused) in &spec.modules {
            let mut t = Timer {
                power: power.clone(),
                starts_paused: *starts_paused,
                ..Default::default()
            };
            if let Some(p) = self.retained.special_powers.get(power)
                && !p.shared
            {
                t.available_on = now + p.reload;
            }
            if *starts_paused {
                t.pause(true, now);
            }
            timers.push(t);
        }
        self.objects[index].as_mut().unwrap().special_powers = timers;
    }
    /// SpecialPowerCreate::onBuildComplete -> onSpecialPowerCreation on every module.
    pub(super) fn special_power_build_complete(&mut self, index: usize) {
        let o = self.objects[index].as_ref().unwrap();
        if !self
            .retained
            .special_power_specs
            .get(o.template)
            .is_some_and(|s| s.create)
        {
            return;
        }
        let player = o.actor.player;
        let now = self.tick;
        for slot in 0..o.special_powers.len() {
            let name = self.objects[index].as_ref().unwrap().special_powers[slot]
                .power
                .clone();
            let Some(p) = self.retained.special_powers.get(&name).cloned() else {
                continue;
            };
            // startPowerRecharge, then a shared power is expressly ready now.
            let available = if p.shared {
                self.set_shared_ready(player, &name, now);
                now
            } else {
                now + p.reload
            };
            let t = &mut self.objects[index].as_mut().unwrap().special_powers[slot];
            t.available_on = available;
            if t.starts_paused {
                t.pause(true, now);
            }
        }
    }
    /// `Player::expressSpecialPowerReadyFrame`.
    fn set_shared_ready(&mut self, player: u32, power: &str, frame: u32) {
        match self
            .shared_power_timers
            .iter_mut()
            .find(|(p, n, _)| *p == player && n == power)
        {
            Some(t) => t.2 = frame,
            None => self
                .shared_power_timers
                .push((player, power.to_owned(), frame)),
        }
    }
    /// `Player::getOrStartSpecialPowerReadyFrame`: a missing timer starts ready now.
    fn shared_ready(&mut self, player: u32, power: &str) -> u32 {
        if let Some(t) = self
            .shared_power_timers
            .iter()
            .find(|(p, n, _)| *p == player && n == power)
        {
            return t.2;
        }
        self.shared_power_timers
            .push((player, power.to_owned(), self.tick));
        self.tick
    }
    /// evaluateSkirmishSpecialPowerIsReady over the player's objects. `cached` is the
    /// parameter's int: -1 never true, a later frame skips the evaluation; it is
    /// updated to the next frame worth checking when no power is ready.
    pub(super) fn special_power_ready(
        &mut self,
        player: u32,
        power: &str,
        cached: &mut i32,
    ) -> bool {
        if *cached == -1 || (*cached > 0 && *cached as u32 > self.tick) {
            return false;
        }
        let mut next = self.tick + 10 * 30; // 10 * LOGICFRAMES_PER_SECOND
        let Some(template) = self.retained.special_powers.get(power).cloned() else {
            *cached = -1;
            return false;
        };
        let candidates: Vec<(usize, usize)> = (0..self.objects.len())
            .filter_map(|i| {
                let o = self.objects[i].as_ref()?;
                let slot = o.special_powers.iter().position(|t| t.power == power)?;
                let constructing = self
                    .construction
                    .as_ref()
                    .and_then(|c| c.report.sites.get(&o.actor.id))
                    .is_some_and(|s| s.under_construction);
                (o.actor.player == player && !constructing && !o.underpowered).then_some((i, slot))
            })
            .collect();
        for (index, slot) in candidates {
            // canUseSpecialPower: sciences are not ported, so a required one is missing.
            if template.science.is_some() {
                continue;
            }
            let t = self.objects[index].as_ref().unwrap().special_powers[slot].clone();
            let ready_frame = if template.shared {
                self.shared_ready(player, power)
            } else if t.paused > 0 {
                t.available_on + (self.tick - t.paused_on)
            } else {
                t.available_on
            };
            let ready = if template.shared {
                self.tick >= ready_frame
            } else {
                t.paused == 0 && self.tick >= t.available_on
            };
            if ready {
                return true;
            }
            next = next.min(ready_frame);
        }
        *cached = next as i32;
        false
    }
}
