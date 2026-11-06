//! Special power readiness: `SpecialPowerModule` construction, `onSpecialPowerCreation`,
//! `isReady`/`getReadyFrame`, the Player's shared timers,
//! `SpecialPowerStore::canUseSpecialPower` and firing (`AIGroup::groupDoSpecialPower*`,
//! `triggerSpecialPower`, `OCLSpecialPower`). See docs/SCRIPTS.md#special-power-readiness.
use super::*;
pub(super) use crate::special_power::Target;
use crate::special_power::{CreateLocation, Kind, Spec, Template, Timer};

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
        // Objects placed before this host step (the start and the map) are complete.
        for index in 0..self.objects.len() {
            if self.objects[index].is_some() {
                self.create_special_powers(index);
                self.special_power_build_complete(index);
            }
        }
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
    /// `SpecialPowerModule::isReady` and the fraction ready (`getPercentReady`).
    pub fn special_power_status(&self, id: u32, power: &str) -> Option<(bool, f32)> {
        let o = self.object(id)?;
        let t = o.special_powers.iter().find(|t| t.power == power)?;
        let template = self.retained.special_powers.get(power)?;
        let player = o.actor.player;
        if template.shared {
            let frame = self
                .shared_power_timers
                .iter()
                .find(|(p, n, _)| *p == player && n == power)
                .map_or(self.tick, |t| t.2);
            let left = frame.saturating_sub(self.tick) as f32;
            return Some((
                self.tick >= frame,
                1.0 - left / (template.reload.max(1) as f32),
            ));
        }
        if t.paused > 0 {
            return Some((false, 0.0));
        }
        let left = t.available_on.saturating_sub(self.tick) as f32;
        Some((
            self.tick >= t.available_on,
            1.0 - left / (template.reload.max(1) as f32),
        ))
    }
    /// The power's `RequiredScience`, when the player lacks it.
    pub fn special_power_locked(&self, player: u32, power: &str) -> bool {
        self.retained
            .special_powers
            .get(power)
            .and_then(|t| t.science.as_ref())
            .is_some_and(|s| !self.has_science(player, s))
    }
    /// `AIGroup::groupDoSpecialPower*`: the source, else every selected member with
    /// the power. `canDoSpecialPower` checks its science and readiness.
    pub(super) fn group_special_power(
        &mut self,
        group: Option<Vec<u32>>,
        source: Option<u32>,
        power: &str,
        target: Target,
    ) {
        let members = match source {
            Some(id) => vec![id],
            None => group.unwrap_or_default(),
        };
        for id in members {
            self.do_special_power(id, power, target);
        }
    }
    fn do_special_power(&mut self, id: u32, power: &str, target: Target) {
        let Some(o) = self.object(id) else {
            return;
        };
        let (player, template, under_power) =
            (o.actor.player, o.template, o.underpowered || o.subdued);
        let Some(slot) = o.special_powers.iter().position(|t| t.power == power) else {
            return;
        };
        if under_power
            || self.special_power_locked(player, power)
            || self.under_construction_site(id)
            || !self.special_power_status(id, power).is_some_and(|s| s.0)
        {
            return;
        }
        let spec = self.retained.special_power_specs[template].clone();
        match spec.kinds.get(slot) {
            Some(Kind::Ocl {
                ocl,
                upgrades,
                location,
            }) => {
                let list = upgrades
                    .iter()
                    .find(|(science, _)| self.has_science(player, science))
                    .map_or(ocl, |(_, list)| list)
                    .clone();
                let origin = self.object(id).unwrap().position;
                let (aim, angle) = match target {
                    Target::None => (origin, 0.0),
                    Target::At(p, angle) => (p, angle),
                    Target::Object(t) => match self.object(t) {
                        Some(o) => (o.position, 0.0),
                        None => return,
                    },
                };
                let creation = match (target, location) {
                    (Target::None, _) => origin,
                    (_, CreateLocation::EdgeNearSource) => self.closest_edge_point(origin),
                    (_, CreateLocation::EdgeNearTarget) => self.closest_edge_point(aim),
                    (_, CreateLocation::EdgeFarthestFromTarget) => {
                        let mut p = self.farthest_edge_point(aim);
                        p[2] += 500.0; // CREATE_ABOVE_LOCATION_HEIGHT
                        p
                    }
                    (_, CreateLocation::AtLocation | CreateLocation::UseOwnerObject) => aim,
                    (_, CreateLocation::AboveLocation) => [aim[0], aim[1], aim[2] + 500.0],
                };
                self.start_power_recharge(id, slot, power);
                self.create_ocl_at(&list, id, creation, aim, angle);
            }
            // The Strategy Center's plan was chosen before this call.
            _ if self.battle_plan_desired(id).is_some() => {}
            _ => self.boundary(id, "special power: module kind not ported"),
        }
    }
    /// `SpecialPowerModule::startPowerRecharge`.
    fn start_power_recharge(&mut self, id: u32, slot: usize, power: &str) {
        let Some(template) = self.retained.special_powers.get(power).cloned() else {
            return;
        };
        let frame = self.tick + template.reload;
        let index = self.index(id).unwrap();
        let o = self.objects[index].as_mut().unwrap();
        if template.shared {
            let player = o.actor.player;
            self.set_shared_ready(player, power, frame);
        } else {
            o.special_powers[slot].available_on = frame;
        }
    }
    /// `TerrainLogic::findClosestEdgePoint` over the map extent.
    pub(super) fn closest_edge_point(&self, p: [f32; 3]) -> [f32; 3] {
        let e = self
            .terrain
            .as_ref()
            .unwrap()
            .info()
            .maximum_pathfind_extent;
        let distances = [
            (p[1] - e.lo[1]).abs(),
            (p[0] - e.hi[0]).abs(),
            (p[1] - e.hi[1]).abs(),
            (p[0] - e.lo[0]).abs(),
        ];
        let mut best = 0;
        for i in 1..4 {
            if distances[i] < distances[best] {
                best = i;
            }
        }
        let (x, y) = match best {
            0 => (p[0], e.lo[1]),
            1 => (e.hi[0], p[1]),
            2 => (p[0], e.hi[1]),
            _ => (e.lo[0], p[1]),
        };
        [x, y, self.ground_height(x, y)]
    }
    /// `TerrainLogic::findFarthestEdgePoint` over the map extent.
    fn farthest_edge_point(&self, p: [f32; 3]) -> [f32; 3] {
        let e = self
            .terrain
            .as_ref()
            .unwrap()
            .info()
            .maximum_pathfind_extent;
        let distances = [
            (p[1] - e.lo[1]).abs(),
            (p[0] - e.hi[0]).abs(),
            (p[1] - e.hi[1]).abs(),
            (p[0] - e.lo[0]).abs(),
        ];
        let mut best = 0;
        for i in 1..4 {
            if distances[i] > distances[best] {
                best = i;
            }
        }
        let (x, y) = match best {
            0 => (p[0], e.lo[1]),
            1 => (e.hi[0], p[1]),
            2 => (p[0], e.hi[1]),
            _ => (e.lo[0], p[1]),
        };
        [x, y, self.ground_height(x, y)]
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
            // canUseSpecialPower: a required science must be owned.
            if self.special_power_locked(player, power) {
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
