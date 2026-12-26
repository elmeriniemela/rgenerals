//! Special power readiness: `SpecialPowerModule` construction, `onSpecialPowerCreation`,
//! `isReady`/`getReadyFrame`, the Player's shared timers,
//! `SpecialPowerStore::canUseSpecialPower` and firing (`AIGroup::groupDoSpecialPower*`,
//! `triggerSpecialPower`, `OCLSpecialPower`). See docs/SCRIPTS.md#special-power-readiness.
use super::*;
pub(super) use crate::special_power::Target;
use crate::special_power::{CreateLocation, Kind, Spec, Template, Timer};

impl World {
    /// Prepare the stock `SpecialPower` definitions and each template's special power
    /// modules once, before simulation; `view_object` is GameData SpecialPowerViewObject.
    pub fn enable_special_powers(
        &mut self,
        templates: Vec<Template>,
        specs: Vec<Spec>,
        view_object: Option<&str>,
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
        identity.update(
            &serde_json::to_vec(&(&templates, &specs, view_object)).map_err(|e| e.to_string())?,
        );
        self.retained.view_object = view_object.and_then(|name| self.template_index(name));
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
    /// `Object::setDisabled` and `clearDisabled` (any type but HELD) call
    /// `pauseAllSpecialPowers`: every countdown stops while the object is disabled and
    /// resumes, credited with the paused frames, once it is not.
    pub(super) fn update_power_pauses(&mut self) {
        let now = self.tick;
        for index in 0..self.objects.len() {
            let Some(o) = self.objects[index].as_ref() else {
                continue;
            };
            let disabled = o.disabled(now);
            if o.special_powers.is_empty() || disabled == o.powers_paused {
                continue;
            }
            let percents: Vec<f32> = o
                .special_powers
                .iter()
                .map(|t| self.percent_ready(o.actor.player, t))
                .collect();
            let o = self.objects[index].as_mut().unwrap();
            o.powers_paused = disabled;
            for (t, percent) in o.special_powers.iter_mut().zip(percents) {
                t.pause(disabled, now, percent);
            }
        }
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
                let percent =
                    self.percent_ready(self.objects[index].as_ref().unwrap().actor.player, &t);
                t.pause(true, now, percent);
            }
            timers.push(t);
        }
        // Map objects ran their upgrade modules before the power definitions were
        // known; an UnpauseSpecialPowerUpgrade that already fired unpauses its power,
        // as the original's initObject runs it after the module constructors.
        let o = self.objects[index].as_ref().unwrap();
        for &slot in &o.upgraded {
            if let ModuleData::Upgrade {
                effect: crate::upgrade::Effect::UnpausePower { power },
                ..
            } = &o.modules[slot]
            {
                for t in timers.iter_mut().filter(|t| &t.power == power) {
                    t.pause(false, now, 0.0);
                }
            }
        }
        self.objects[index].as_mut().unwrap().special_powers = timers;
        self.cash_bounty_creation(index, Bounty::Created);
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
        for slot in 0..o.special_powers.len() {
            self.special_power_creation(index, slot);
        }
        self.cash_bounty_creation(index, Bounty::Any);
    }
    /// `SpecialPowerModule::onSpecialPowerCreation`: startPowerRecharge, a shared
    /// power expressly ready now, and a StartsPaused module paused.
    fn special_power_creation(&mut self, index: usize, slot: usize) {
        let o = self.objects[index].as_ref().unwrap();
        let (player, now) = (o.actor.player, self.tick);
        let name = o.special_powers[slot].power.clone();
        let Some(p) = self.retained.special_powers.get(&name).cloned() else {
            return;
        };
        let available = if p.shared {
            self.set_shared_ready(player, &name, now);
            now
        } else {
            now + p.reload
        };
        let t = &mut self.objects[index].as_mut().unwrap().special_powers[slot];
        t.available_on = available;
        if t.starts_paused {
            let t = t.clone();
            let percent = self.percent_ready(player, &t);
            self.objects[index].as_mut().unwrap().special_powers[slot].pause(true, now, percent);
        }
    }
    /// `Player::addScience`: each of the player's special power modules requiring the
    /// science runs onSpecialPowerCreation and is then ready now (`setReadyFrame`,
    /// which also restamps the paused frame); CashBountyPower raises the bounty.
    pub(super) fn science_added(&mut self, player: u32, science: &str) {
        let now = self.tick;
        for index in 0..self.objects.len() {
            let Some(o) = self.objects[index].as_ref() else {
                continue;
            };
            if o.actor.player != player {
                continue;
            }
            for slot in 0..o.special_powers.len() {
                let o = self.objects[index].as_ref().unwrap();
                let required = self
                    .retained
                    .special_powers
                    .get(&o.special_powers[slot].power)
                    .and_then(|p| p.science.as_deref());
                if required != Some(science) {
                    continue;
                }
                self.special_power_creation(index, slot);
                let t = &mut self.objects[index].as_mut().unwrap().special_powers[slot];
                t.available_on = now;
                t.paused_on = now;
            }
        }
        self.cash_bounty_science(player, science);
    }
    /// `TheSpecialPowerStore::findSpecialPowerTemplate`.
    pub fn special_power_template(&self, power: &str) -> Option<&crate::special_power::Template> {
        self.retained.special_powers.get(power)
    }
    /// `SpecialPowerModule::isReady` and the fraction ready (`getPercentReady`).
    pub fn special_power_status(&self, id: u32, power: &str) -> Option<(bool, f32)> {
        let o = self.object(id)?;
        let t = o.special_powers.iter().find(|t| t.power == power)?;
        self.retained.special_powers.get(power)?;
        Some((
            self.power_ready(o.actor.player, t),
            self.percent_ready(o.actor.player, t),
        ))
    }
    /// `SpecialPowerModule::isReady`: a shared power by its player's frame, else
    /// unpaused at or past `m_availableOnFrame`.
    fn power_ready(&self, player: u32, t: &Timer) -> bool {
        match self.retained.special_powers.get(&t.power) {
            Some(p) if p.shared => self.tick >= self.shared_ready_frame(player, &t.power),
            _ => t.paused == 0 && self.tick >= t.available_on,
        }
    }
    fn shared_ready_frame(&self, player: u32, power: &str) -> u32 {
        self.shared_power_timers
            .iter()
            .find(|(p, n, _)| *p == player && n == power)
            .map_or(self.tick, |t| t.2)
    }
    /// `SpecialPowerModule::getPercentReady`: a paused countdown shows the percent it
    /// had when the pause began (a ready one 0.99999, so it is not ready).
    pub(super) fn percent_ready(&self, player: u32, t: &Timer) -> f32 {
        if t.paused > 0 && t.paused_percent == 1.0 {
            return 0.99999;
        }
        let Some(template) = self.retained.special_powers.get(&t.power) else {
            return 0.0;
        };
        if self.power_ready(player, t) {
            return 1.0;
        }
        if t.paused > 0 {
            return t.paused_percent;
        }
        let ready = if template.shared {
            self.shared_ready_frame(player, &t.power)
        } else {
            t.available_on
        };
        let left = ready.saturating_sub(self.tick) as f32;
        1.0 - left / (template.reload.max(1) as f32)
    }
    /// `SpecialPowerModule::getReadyFrame`: the player's frame for a shared power,
    /// else the module's, pushed back by the frames paused so far.
    pub fn special_power_ready_frame(&self, id: u32, power: &str) -> Option<u32> {
        let o = self.object(id)?;
        let t = o.special_powers.iter().find(|t| t.power == power)?;
        if self.retained.special_powers.get(power)?.shared {
            return Some(
                self.shared_power_timers
                    .iter()
                    .find(|(p, n, _)| *p == o.actor.player && n == power)
                    .map_or(self.tick, |t| t.2),
            );
        }
        Some(if t.paused > 0 {
            t.available_on + (self.tick - t.paused_on)
        } else {
            t.available_on
        })
    }
    /// `Player::findMostReadyShortcutSpecialPowerOfType` (`doFindSpecialPowerSourceObject`):
    /// the player's first object whose first module of the power's SpecialPowerType is
    /// ready, else the one ready soonest; a disabled one only as a last resort. A `None`
    /// type is `hasAnyShortcutSpecialPower` (any ShortcutPower module).
    pub fn most_ready_shortcut_power(&self, player: u32, power: Option<&str>) -> Option<u32> {
        let kind = match power {
            Some(p) => Some(self.retained.special_powers.get(p)?.kind.clone()),
            None => None,
        };
        let (mut best, mut lowest) = (None, u32::MAX);
        for (index, o) in self.objects.iter().enumerate() {
            let Some(o) = o else { continue };
            if lowest == 0 {
                break;
            }
            if !self.shortcut_candidate(o) || o.actor.player != player {
                continue;
            }
            let Some(slot) = self.shortcut_module(index, kind.as_deref()) else {
                continue;
            };
            if kind.is_none() {
                return Some(o.actor.id);
            }
            let frame = self.shortcut_ready_frame(o, slot);
            if frame < self.tick {
                return Some(o.actor.id);
            } else if frame < lowest {
                (best, lowest) = (Some(o.actor.id), frame);
            }
        }
        best
    }
    /// `Player::countReadyShortcutSpecialPowersOfType`; a shared power counts once.
    pub fn count_ready_shortcut_powers(&self, player: u32, power: &str) -> usize {
        let Some(kind) = self
            .retained
            .special_powers
            .get(power)
            .map(|t| t.kind.clone())
        else {
            return 0;
        };
        let mut ready = 0;
        for (index, o) in self.objects.iter().enumerate() {
            let Some(o) = o else { continue };
            if !self.shortcut_candidate(o) || o.actor.player != player {
                continue;
            }
            let Some(slot) = self.shortcut_module(index, Some(&kind)) else {
                continue;
            };
            let shared = self
                .retained
                .special_powers
                .get(&o.special_powers[slot].power)
                .is_some_and(|t| t.shared);
            if shared && ready == 1 {
                return ready;
            }
            if self.shortcut_ready_frame(o, slot) < self.tick {
                ready += 1;
            }
        }
        ready
    }
    /// Not under construction, sold or effectively dead.
    fn shortcut_candidate(&self, o: &Object) -> bool {
        !self.under_construction(o.actor.id)
            && !self.selling().iter().any(|(id, _)| *id == o.actor.id)
            && !Self::effectively_dead(o)
    }
    /// `findSpecialPowerModuleInterface(type)` (or the first ShortcutPower module for
    /// no type), unless it is ScriptedSpecialPowerOnly.
    fn shortcut_module(&self, index: usize, kind: Option<&str>) -> Option<usize> {
        let o = self.objects[index].as_ref()?;
        let spec = self.retained.special_power_specs.get(o.template)?;
        let slot = o.special_powers.iter().position(|t| {
            self.retained
                .special_powers
                .get(&t.power)
                .is_some_and(|p| kind.map_or(p.shortcut, |k| p.kind == k))
        })?;
        (!spec.script_only.get(slot).copied().unwrap_or(false)).then_some(slot)
    }
    /// `SpecialPowerModule::getReadyFrame`, with a disabled object at UINT_MAX - 10.
    fn shortcut_ready_frame(&self, o: &Object, slot: usize) -> u32 {
        if o.disabled(self.tick) || o.held {
            return u32::MAX - 10;
        }
        let t = &o.special_powers[slot];
        if self
            .retained
            .special_powers
            .get(&t.power)
            .is_some_and(|p| p.shared)
        {
            // getOrStartSpecialPowerReadyFrame: an unstarted timer is ready this frame.
            return self
                .shared_power_timers
                .iter()
                .find(|(p, n, _)| *p == o.actor.player && *n == t.power)
                .map_or(self.tick, |t| t.2);
        }
        if t.paused > 0 {
            t.available_on + (self.tick - t.paused_on)
        } else {
            t.available_on
        }
    }
    /// The power's `RequiredScience`, when the player lacks it.
    pub fn special_power_locked(&self, player: u32, power: &str) -> bool {
        self.retained
            .special_powers
            .get(power)
            .and_then(|t| t.science.as_ref())
            .is_some_and(|s| !self.has_science(player, s))
    }
    /// `ScriptActions::doSkirmishFireSpecialPowerAtMostCost`: the first ready module of
    /// each of the player's teams fires at `AIPlayer::computeSuperweaponTarget`'s most valuable spot.
    pub(super) fn fire_special_power_at_most_cost(&mut self, player: u32, power: &str) {
        let Some(enemy) = self.skirmish_enemy(player) else {
            return;
        };
        let Some(template) = self.retained.special_powers.get(power).cloned() else {
            return;
        };
        let radius = template.radius.max(50.0);
        let sources: Vec<u32> = self
            .objects()
            .filter(|o| {
                o.actor.player == player && o.special_powers.iter().any(|t| t.power == power)
            })
            .map(|o| o.actor.id)
            .collect();
        // Each team (instance) fires its first ready source only.
        let mut fired = Vec::new();
        for id in sources {
            let team = self.object(id).map(|o| (o.team, o.team_instance));
            if fired.contains(&team) || !self.special_power_status(id, power).is_some_and(|s| s.0) {
                continue;
            }
            fired.push(team);
            // Player::computeSuperweaponTarget answers only through a computer
            // player's AI; a script's zero location fires nothing.
            let Some(at) = self.compute_superweapon_target(player, &template.kind, enemy, radius)
            else {
                continue;
            };
            // A Sneak Attack must find room for its ReferenceObject
            // (Player::calcClosestConstructionZoneLocation); failing that it holds fire.
            let mut at = at;
            if template.kind == "SPECIAL_SNEAK_ATTACK"
                && let Some(reference) = self.power_reference(id, power)
            {
                match self.closest_construction_zone(player, &reference, at) {
                    Some(q) => at = q,
                    None => continue,
                }
            }
            if at[0] * at[0] + at[1] * at[1] + at[2] * at[2] > 0.0 {
                self.do_special_power(id, power, Target::At(at, 0.0), false);
            }
        }
    }
    /// OCLSpecialPower's ReferenceObject for `power` on `id`.
    fn power_reference(&self, id: u32, power: &str) -> Option<String> {
        let o = self.object(id)?;
        let slot = o.special_powers.iter().position(|t| t.power == power)?;
        match self.retained.special_power_specs[o.template]
            .kinds
            .get(slot)?
        {
            Kind::Ocl { reference, .. } => reference.clone(),
            _ => None,
        }
    }
    /// `AIPlayer::calcClosestConstructionZoneLocation`. Quirks kept: a spot whose first,
    /// overlap-only test passes is a failure (`valid` stays false), and each edge's
    /// second test does not stop its loop, so it only counts on the loop's last step.
    fn closest_construction_zone(
        &self,
        player: u32,
        reference: &str,
        at: [f32; 3],
    ) -> Option<[f32; 3]> {
        let template = self.template_index(reference)?;
        let angle = self.skirmish.as_ref()?.angles[template];
        if !self.ai_object_overlap(template, at, angle) {
            return None;
        }
        let legal = |x: f32, y: f32| {
            self.legal_build(player, None, template, [x, y, at[2]], angle)
                .is_ok()
        };
        let cell = crate::pathfinding::CELL_SIZE;
        let mut ring = 0.0;
        while ring < 2.0 * 20.0 * cell {
            let offset = ring / 2.0;
            let mut found = None;
            let y = at[1] - offset;
            let mut x = at[0] - offset;
            while x <= at[0] + offset {
                if legal(x, y) {
                    found = Some([x, y]);
                    break;
                }
                found = legal(x, y + ring).then_some([x, y + ring]);
                x += cell;
            }
            if found.is_none() {
                let x = at[0] - offset;
                let mut y = at[1] - offset;
                while y <= at[1] + offset {
                    if legal(x, y) {
                        found = Some([x, y]);
                        break;
                    }
                    found = legal(x + ring, y).then_some([x + ring, y]);
                    y += cell;
                }
            }
            if let Some([x, y]) = found {
                return Some([x, y, at[2]]);
            }
            ring += 2.0 * cell;
        }
        None
    }
    /// `Player::computeSuperweaponTarget` through the player's AI.
    /// AISkirmishPlayer mines its own base entrances with Cluster Mines; otherwise
    /// `AIPlayer::computeSuperweaponTarget` scans a grid of up to 10x10 spots over the
    /// enemy's structure positions (the map extent without any; only x is inset by
    /// the radius) from a random corner, then fine-tunes the best spot along the
    /// 11-step diagonal its `(x-5)` offsets on both axes trace, averaging ties.
    fn compute_superweapon_target(
        &mut self,
        player: u32,
        kind: &str,
        enemy: u32,
        radius: f32,
    ) -> Option<[f32; 3]> {
        let i = self.ai_index(player)?;
        if !self.ai_ref(i).mission
            && matches!(kind, "SPECIAL_CLUSTER_MINES" | "NUKE_SPECIAL_CLUSTER_MINES")
        {
            return Some(self.ai_cluster_mine_target(i));
        }
        let radius = radius.max(1.0);
        let mut b = self.structure_bounds(enemy);
        if b == [0.0; 4] {
            let e = self.terrain.as_ref()?.info().extent;
            b = [e.lo[0], e.lo[1], e.hi[0], e.hi[1]];
        }
        b[0] += radius;
        b[2] -= radius;
        if b[2] < b[0] {
            b[0] = (b[0] + b[2]) / 2.0;
            b[2] = b[0];
        }
        if b[3] < b[1] {
            b[1] = (b[1] + b[3]) / 2.0;
            b[3] = b[1];
        }
        let (w, h) = (b[2] - b[0], b[3] - b[1]);
        let count = |v: f32| (((v / radius).ceil() as i32) + 1).min(10);
        let (nx, ny) = (count(w), count(h));
        // Sneak attacks seek rich areas that are poorly defended.
        let military = kind != "SPECIAL_SNEAK_ATTACK";
        let targets = self.superweapon_targets(enemy, military);
        let value = |c: [f32; 2], r: f32| superweapon_value(&targets, c, r);
        let corner = self.random.logic.int(1, 4);
        let (dx, sx) = if corner == 1 || corner == 3 {
            (1, 0)
        } else {
            (-1, nx)
        };
        let (dy, sy) = if corner <= 2 { (1, 0) } else { (-1, ny) };
        let mut cash = -1;
        let mut best = [b[0], b[1]];
        for x in 0..nx {
            for y in 0..ny {
                let p = [
                    b[0] + (w * (sx + dx * x) as f32) / nx as f32,
                    b[1] + (h * (sy + dy * y) as f32) / ny as f32,
                ];
                let v = value(p, 2.0 * radius);
                if v > cash {
                    cash = v;
                    best = p;
                }
            }
        }
        let (mut very, mut count, mut cash) = ([0.0f32; 2], 0, -1);
        for x in 0..11 {
            for _ in 0..11 {
                let d = (x - 5) as f32 * (radius / 10.0);
                let p = [best[0] + d, best[1] + d];
                let v = value(p, radius);
                if v > cash {
                    cash = v;
                    very = p;
                    count = 1;
                } else if v == cash {
                    very = [very[0] + p[0], very[1] + p[1]];
                    count += 1;
                }
            }
        }
        if cash <= -1 {
            return None;
        }
        if count > 1 {
            very = [very[0] / count as f32, very[1] / count as f32];
        }
        let e = self.terrain.as_ref()?.info().extent;
        let ground = self.ground_height(
            very[0].clamp(e.lo[0], e.hi[0]),
            very[1].clamp(e.lo[1], e.hi[1]),
        );
        Some([very[0], very[1], ground])
    }
    /// The enemy's objects as `getPlayerSuperweaponValue` weighs them: position,
    /// `calcCostToBuild` scaled for command centers and superweapons (a tenth, or
    /// five times for a sneak attack) and whether it counts against the spot (a
    /// sneak attack's base defenses and non-dozer, non-harvester units). Flying
    /// aircraft are left out when military units count.
    fn superweapon_targets(&self, enemy: u32, military: bool) -> Vec<([f32; 2], f32, bool)> {
        let mut costs = std::collections::HashMap::<usize, f32>::new();
        let mut targets = Vec::new();
        for o in self.objects().filter(|o| o.actor.player == enemy) {
            let t = &self.templates[o.template];
            let kind = |k: &str| t.is_kind_of(k);
            let hostile = !military
                && (kind("FS_BASE_DEFENSE")
                    || kind("TECH_BASE_DEFENSE")
                    || ((kind("VEHICLE") || kind("INFANTRY"))
                        && !kind("DOZER")
                        && !kind("HARVESTER")));
            if military && kind("AIRCRAFT") && self.significantly_above_terrain(o) {
                continue; // Don't target flying aircraft. OK if in the airstrip.
            }
            let mut value = *costs
                .entry(o.template)
                .or_insert_with(|| self.build_cost(enemy, o.template) as f32);
            for k in ["COMMANDCENTER", "FS_SUPERWEAPON"] {
                if kind(k) {
                    value = if military { value / 10.0 } else { value * 5.0 };
                }
            }
            targets.push(([o.position[0], o.position[1]], value, hostile));
        }
        targets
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
            // canDoSpecialPowerAtObject (CMD_FROM_PLAYER): not at a fogged object.
            if let Target::Object(t) = target
                && self.shrouded_for_action(id, t, CommandSource::Player)
            {
                continue;
            }
            // canDoSpecialPower, then doSpecialPower and friend_setUndetectedDefector(FALSE):
            // a player's power blows an undetected defector's cover.
            let usable = self.object(id).is_some_and(|o| {
                !o.disabled(self.tick)
                    && !self.special_power_locked(o.actor.player, power)
                    && self.special_power_status(id, power).is_some_and(|s| s.0)
            });
            self.do_special_power(id, power, target, false);
            if usable && let Some(i) = self.index(id) {
                self.objects[i].as_mut().unwrap().defector_until = 0;
            }
            self.drive_particle_beam(id);
        }
    }
    /// `Object::doSpecialPower*`; a `forced` (script) call skips canUseSpecialPower's
    /// science check and the player path's readiness, keeping the module's pause.
    /// `Object::doSpecialPowerUsingWaypoints` from a script (forced) and
    /// `SpecialPowerModule::doSpecialPowerUsingWaypoints`: a disabled object or a
    /// paused module does nothing. The Particle Cannon follows the path; a
    /// SpecialAbilityUpdate runs as a no-target command; others only trigger.
    pub(super) fn do_special_power_using_waypoints(
        &mut self,
        id: u32,
        power: &str,
        waypoint: usize,
    ) {
        let Some(o) = self.object(id) else {
            return;
        };
        let (player, template) = (o.actor.player, o.template);
        let Some(slot) = o.special_powers.iter().position(|t| t.power == power) else {
            return;
        };
        if o.disabled(self.tick) || o.special_powers[slot].paused > 0 {
            return;
        }
        self.academy_special_power(player, power);
        self.missile_launcher_fired(id, power);
        let cannon =
            self.object(id).unwrap().modules.iter().any(
                |m| matches!(m, ModuleData::ParticleCannon { data, .. } if data.power == power),
            );
        let ability = matches!(
            self.retained.special_power_specs[template].kinds.get(slot),
            Some(Kind::SpecialAbility)
        );
        // A SpecialAbilityUpdate gets neither target object nor position: it runs as
        // a no-target command (m_noTargetCommand) and starts the attack itself.
        if ability && !cannon {
            if self.initiate_spectre(id, power, Target::None, false) {
                return;
            }
            match self.ability_slot(id, power) {
                Some(ability) => self.initiate_ability(id, ability, Target::None),
                None => self.boundary(id, "special power: ability kind not ported"),
            }
            return;
        }
        self.trigger_special_power(id, slot, power, None);
        if cannon {
            let index = self.index(id).unwrap();
            self.fire_particle_cannon_on_path(index, waypoint);
        }
    }
    /// OCLSpecialPower's OCLAdjustPositionToPassable: findPositionAround with
    /// FPF_CLEAR_CELLS_ONLY out to MAX_ADJUST_RADIUS (500); the target itself when
    /// nothing is found.
    fn adjust_to_clear_cell(&mut self, target: [f32; 3]) -> [f32; 3] {
        let options = crate::supply::FindOptions {
            min_radius: 0.0,
            max_radius: 500.0,
            ignore: 0,
            source_to_path: 0,
            max_z_delta: 1e10,
            ally_units_of: 0,
            clear_cells_only: true,
        };
        let Some(finder) = self.pathfinder.as_ref() else {
            return target;
        };
        let mut rng = self.random.logic.clone();
        let found = self.find_position_around(target, &options, &mut rng, finder);
        self.random.logic = rng;
        found.unwrap_or(target)
    }
    pub(super) fn do_special_power(&mut self, id: u32, power: &str, target: Target, forced: bool) {
        let Some(o) = self.object(id) else {
            return;
        };
        let (player, template, under_power) = (o.actor.player, o.template, o.disabled(self.tick));
        let Some(slot) = o.special_powers.iter().position(|t| t.power == power) else {
            return;
        };
        let usable = if forced {
            o.special_powers[slot].paused == 0
        } else {
            !self.special_power_locked(player, power)
                && self.special_power_status(id, power).is_some_and(|s| s.0)
        };
        if under_power || self.under_construction_site(id) || !usable {
            return;
        }
        // initiateIntentToDoSpecialPower: recordSpecialPowerUsed, and the
        // SpecialPowerUpdateModules' intent (a launcher's door starts closing).
        self.academy_special_power(player, power);
        self.missile_launcher_fired(id, power);
        // The Strategy Center's BattlePlanUpdate took the plan before this call.
        if self
            .object(id)
            .unwrap()
            .modules
            .iter()
            .any(|m| matches!(m, ModuleData::BattlePlan { data, .. } if data.power == power))
        {
            return;
        }
        let spec = self.retained.special_power_specs[template].clone();
        match spec.kinds.get(slot) {
            Some(&Kind::CleanupArea { move_range }) => {
                if let Target::At(position, _) = target {
                    self.cleanup_area(id, position, move_range);
                }
            }
            Some(Kind::Ocl {
                ocl,
                upgrades,
                location,
                adjust_to_passable,
                ..
            }) => {
                let adjust = *adjust_to_passable;
                let list = upgrades
                    .iter()
                    .find(|(science, _)| self.has_science(player, science))
                    .map_or(ocl, |(_, list)| list)
                    .clone();
                let origin = self.object(id).unwrap().position;
                let (aim, angle) = match target {
                    Target::None => (origin, 0.0),
                    Target::At(p, angle) if adjust => (self.adjust_to_clear_cell(p), angle),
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
                let location = (!matches!(target, Target::None)).then_some(aim);
                self.trigger_special_power(id, slot, power, location);
                self.create_ocl_at(&list, id, creation, aim, angle);
            }
            Some(&Kind::SpyVision { base, bonus, max }) => {
                // SpyVisionSpecialPower::doSpecialPower: a container adds a bonus per
                // rider, capped.
                self.trigger_special_power(id, slot, power, None);
                let index = self.index(id).unwrap();
                let mut duration = base;
                if self.transport_data(index).is_some() {
                    duration += self.riders(id).len() as u32 * bonus;
                    duration = duration.min(max);
                }
                self.activate_spy_vision(index, duration);
            }
            // The Particle Cannon's SpecialAbility drives its update module.
            Some(Kind::SpecialAbility)
                if self.object(id).is_some_and(|o| {
                        o.modules.iter().any(|m| {
                            matches!(m, ModuleData::ParticleCannon { data, .. } if data.power == power)
                        })
                    }) =>
            {
                let aim = match target {
                    Target::At(p, _) => p,
                    Target::Object(t) => match self.object(t) {
                        Some(o) => o.position,
                        None => return,
                    },
                    Target::None => return,
                };
                self.trigger_special_power(id, slot, power, Some(aim));
                let index = self.index(id).unwrap();
                self.fire_particle_cannon(index, aim);
            }
            // A SpecialAbilityUpdate starts the attack (UpdateModuleStartsAttack) and
            // marks the power triggered when its preparation starts.
            Some(Kind::SpecialAbility) => {
                if self.initiate_spectre(id, power, target, forced) { return; }
                let Some(ability) = self.ability_slot(id, power) else {
                    self.boundary(id, "special power: ability kind not ported");
                    return;
                };
                if let Target::Object(target) = target
                    && !self.can_do_ability_at(id, power, target)
                {
                    return;
                }
                self.initiate_ability(id, ability, target);
            }
            Some(&Kind::FireWeapon { max_shots }) => {
                // FireWeaponPower: SpecialPowerModule's trigger, reloadAllAmmo(TRUE),
                // then aiAttackPosition / aiAttackObject (CMD_FROM_AI) with at most
                // MaxShotsToFire shots. Without a target it attacks nothing.
                let location = match target {
                    Target::At(p, _) => Some(p),
                    Target::Object(t) => self.object(t).map(|o| o.position),
                    Target::None => None,
                };
                self.trigger_special_power(id, slot, power, location);
                let index = self.index(id).unwrap();
                self.reload_all_ammo(index);
                if self.object(id).unwrap().ai.is_none() {
                    return;
                }
                match target {
                    Target::At(p, _) => {
                        self.attack_position_order(id, p, CommandSource::Ai, max_shots)
                    }
                    Target::Object(t) => {
                        self.attack_object_order(id, t, false);
                        self.set_max_shots_for_group(&[id], max_shots);
                    }
                    Target::None => {}
                }
            }
            Some(Kind::CashHack { amount, upgrades }) => {
                if let Target::Object(victim) = target {
                    let amount = upgrades
                        .iter()
                        .find(|(science, _)| self.has_science(player, science))
                        .map_or(*amount, |(_, a)| *a);
                    self.cash_hack(id, slot, power, victim, amount);
                }
            }
            Some(Kind::BaikonurLaunch { detonation }) => {
                // BaikonurLaunchPower::doSpecialPower opens the door; at a location
                // the detonation object is made on the launcher's team.
                let location = match target {
                    Target::At(p, _) => Some(p),
                    Target::Object(t) => self.object(t).map(|o| o.position),
                    Target::None => None,
                };
                self.trigger_special_power(id, slot, power, location);
                match target {
                    Target::None => {
                        let index = self.index(id).unwrap();
                        self.objects[index]
                            .as_mut()
                            .unwrap()
                            .conditions
                            .launch_door_open = true;
                    }
                    Target::At(p, _) if self.template_index(detonation).is_some() => {
                        let team = self.object(id).unwrap().team_instance;
                        if let Some(d) = self.new_payload_object(detonation, player, p, 0.0)
                            && let Some(team) = team
                            && self.teams.is_some()
                        {
                            self.assign_team_instance(d, team);
                        }
                    }
                    _ => {}
                }
            }
            _ => self.boundary(id, "special power: module kind not ported"),
        }
    }
    /// `CashHackSpecialPower::doSpecialPowerAtObject`: the power triggers at the
    /// victim, then up to `amount` of its owner's money moves to ours (counted as
    /// earned).
    fn cash_hack(&mut self, id: u32, slot: usize, power: &str, victim: u32, amount: u32) {
        let Some(v) = self.object(victim) else { return };
        let at = v.position;
        self.trigger_special_power(id, slot, power, Some(at));
        self.steal_cash(id, victim, amount);
    }
    /// Up to `amount` of the money of `victim`'s owner moves to the owner of `id`
    /// (counted as earned), with the green GUI:AddCash 20 above the thief and the red
    /// GUI:LoseCash 30 above the victim. Returns the cash moved.
    pub(super) fn steal_cash(&mut self, id: u32, victim: u32, amount: u32) -> u32 {
        let o = self.object(id).unwrap();
        let (ours, position) = (o.actor.player, o.position);
        let Some(v) = self.object(victim) else {
            return 0;
        };
        let (theirs, lost_at) = (v.actor.player, v.position);
        let Some(c) = self.construction.as_mut() else {
            return 0;
        };
        let cash = c
            .report
            .players
            .get(&theirs)
            .map_or(0, |p| p.money)
            .min(amount);
        if cash == 0 || !c.report.players.contains_key(&ours) {
            return 0;
        }
        c.report.players.get_mut(&theirs).unwrap().money -= cash;
        let p = c.report.players.get_mut(&ours).unwrap();
        p.money = p.money.wrapping_add(cash);
        p.earned = p.earned.wrapping_add(cash);
        self.academy_income(ours);
        self.notices.push(Notice::Cash {
            object: id,
            player: ours,
            amount: cash as i32,
            position: [position[0], position[1], position[2] + 20.0],
            scatter: None,
            stealth: false,
            color: Some([0, 255, 0]),
            lose: false,
        });
        self.notices.push(Notice::Cash {
            object: victim,
            player: theirs,
            amount: cash as i32,
            position: [lost_at[0], lost_at[1], lost_at[2] + 30.0],
            scatter: None,
            stealth: false,
            color: Some([255, 0, 0]),
            lose: true,
        });
        cash
    }
    /// `SpecialPowerModule::triggerSpecialPower`: a view object at the location, then the
    /// recharge.
    pub(super) fn trigger_special_power(
        &mut self,
        id: u32,
        slot: usize,
        power: &str,
        location: Option<[f32; 3]>,
    ) {
        if let Some(location) = location {
            self.create_view_object(id, power, location);
        }
        self.notices.push(Notice::PowerTriggered {
            object: id,
            power: power.to_owned(),
            location,
        });
        // ScriptEngine::notifyOfTriggeredSpecialPower; completion is
        // SpecialPowerCompletionDie's.
        if let Some(o) = self.object(id) {
            self.powers_triggered
                .push((o.actor.player, power.to_owned(), id));
        }
        self.start_power_recharge(id, slot, power);
    }
    /// `SpecialPowerModule::createViewObject`: the SpecialPowerViewObject of the
    /// controller sees ViewObjectRange for ViewObjectDuration (`DeletionUpdate`).
    fn create_view_object(&mut self, id: u32, power: &str, location: [f32; 3]) {
        let Some(template) = self.retained.special_powers.get(power) else {
            return;
        };
        let (range, duration) = (template.view_range, template.view_duration);
        let (Some(view), Some(o)) = (self.retained.view_object, self.object(id)) else {
            return;
        };
        if range == 0.0 || duration == 0 {
            return;
        }
        let setup = Setup {
            id: None,
            player: o.actor.player,
            unit: self.templates[view].name.clone(),
            position: location,
            angle: 0.0,
            aim_inputs: AimInputs {
                relative_angle: 0.0,
                aim_delta: 0.0,
                preventing_aim: false,
            },
            module_tags: None,
            team: None,
        };
        let Ok(view) = self.new_object(&setup) else {
            return;
        };
        self.register_spawned(view)
            .expect("registration of a view object");
        self.set_shroud_clearing_range(view, range);
        // DeletionUpdate::setLifetimeRange(duration, duration).
        let o = self.object(view).unwrap();
        let handle = o.handles.iter().copied().find(|&h| {
            matches!(
                o.modules[self.module_refs[h].slot],
                ModuleData::Deletion { .. }
            )
        });
        if let Some(handle) = handle {
            let delay = (self.random.logic.int(duration as i32, duration as i32) as u32).max(1);
            let now = self.tick;
            self.scheduler.set_wake_delay(handle, now, delay);
        }
    }
    /// doNamedSetSpecialPowerCountdown: the unit's module of the power gets
    /// `setReadyFrame(now + seconds)`, which also restamps its paused frame. A shared
    /// power's player timer is untouched, as in the original.
    pub(super) fn named_set_special_power_countdown(
        &mut self,
        unit: &str,
        power: &str,
        seconds: i32,
    ) {
        let Some(id) = self.unit_named(unit).map(|o| o.actor.id) else {
            return;
        };
        if !self.retained.special_powers.contains_key(power) {
            return;
        }
        let now = self.tick;
        let index = self.index(id).unwrap();
        let o = self.objects[index].as_mut().unwrap();
        if let Some(t) = o.special_powers.iter_mut().find(|t| t.power == power) {
            t.available_on = now.wrapping_add_signed(seconds * 30);
            t.paused_on = now;
        }
    }
    /// doNamedAddSpecialPowerCountdown: `setReadyFrame(getReadyFrame() + seconds)` on
    /// the unit's module of the power.
    pub(super) fn named_add_special_power_countdown(
        &mut self,
        unit: &str,
        power: &str,
        seconds: i32,
    ) {
        let Some(id) = self.unit_named(unit).map(|o| o.actor.id) else {
            return;
        };
        if !self.retained.special_powers.contains_key(power) {
            return;
        }
        let Some(ready) = self.special_power_ready_frame(id, power) else {
            return;
        };
        let now = self.tick;
        let index = self.index(id).unwrap();
        let o = self.objects[index].as_mut().unwrap();
        if let Some(t) = o.special_powers.iter_mut().find(|t| t.power == power) {
            t.available_on = ready.wrapping_add_signed(seconds * 30);
            t.paused_on = now;
        }
    }
    /// `SpecialPowerModule::startPowerRecharge`.
    pub(super) fn start_power_recharge(&mut self, id: u32, slot: usize, power: &str) {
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
    /// `TerrainLogic::findClosestEdgePoint` over the map extent (getExtent: the
    /// active boundary). Only the nearest edge's axis moves.
    pub(super) fn closest_edge_point(&self, p: [f32; 3]) -> [f32; 3] {
        let e = self.terrain.as_ref().unwrap().info().extent;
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
    pub(super) fn farthest_edge_point(&self, p: [f32; 3]) -> [f32; 3] {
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
    /// SpecialPowerModule::getPercentReady() == 1 for the object's module of `power`:
    /// isReady (a shared power: the player's ready frame has come; otherwise
    /// unpaused at or after the available frame), unless it was paused while ready.
    pub(super) fn special_power_module_ready(&mut self, id: u32, power: &str) -> bool {
        let Some(o) = self.object(id) else {
            return false;
        };
        let Some(t) = o.special_powers.iter().find(|t| t.power == power).cloned() else {
            return false;
        };
        let player = o.actor.player;
        let shared = self
            .retained
            .special_powers
            .get(power)
            .is_some_and(|p| p.shared);
        if shared {
            let frame = self.shared_ready(player, power);
            self.tick >= frame && !(t.paused > 0 && t.paused_on >= frame)
        } else {
            t.paused == 0 && self.tick >= t.available_on
        }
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
                (o.actor.player == player && !constructing && !o.disabled(self.tick))
                    .then_some((i, slot))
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

/// Which CashBountyPower modules raise the bounty.
#[derive(Clone, Copy)]
pub(super) enum Bounty<'a> {
    /// `onObjectCreated`: those whose RequiredScience the player has.
    Created,
    /// SpecialPowerCreate's build complete (`onSpecialPowerCreation` on every module,
    /// whatever the sciences).
    Any,
    /// `Player::addScience`: those requiring this science.
    Science(&'a str),
}

impl World {
    /// `CashBountyPower::onObjectCreated` and `onSpecialPowerCreation`: the player
    /// keeps the highest Bounty.
    pub(super) fn cash_bounty_creation(&mut self, index: usize, science: Bounty) {
        let o = self.objects[index].as_ref().unwrap();
        let player = o.actor.player;
        let Some(spec) = self.retained.special_power_specs.get(o.template) else {
            return;
        };
        let mut best = None::<f32>;
        for (slot, kind) in spec.kinds.iter().enumerate() {
            let crate::special_power::Kind::CashBounty { bounty } = *kind else {
                continue;
            };
            let required = spec
                .modules
                .get(slot)
                .and_then(|(power, _)| self.retained.special_powers.get(power))
                .and_then(|t| t.science.clone());
            let applies = match (science, &required) {
                (Bounty::Any, _) => true,
                (Bounty::Created, Some(r)) => self.has_science(player, r),
                (Bounty::Science(s), Some(r)) => r == s,
                (_, None) => false,
            };
            if applies {
                best = Some(best.map_or(bounty, |b: f32| b.max(bounty)));
            }
        }
        if let Some(bounty) = best
            && let Some(p) = self
                .construction
                .as_mut()
                .and_then(|c| c.report.players.get_mut(&player))
            && bounty > p.cash_bounty
        {
            p.cash_bounty = bounty;
        }
    }
    /// `Player::addScience` waking its powers: each object's CashBountyPower with that
    /// RequiredScience runs `onSpecialPowerCreation`.
    pub(super) fn cash_bounty_science(&mut self, player: u32, science: &str) {
        let owned: Vec<usize> = (0..self.objects.len())
            .filter(|&i| {
                self.objects[i]
                    .as_ref()
                    .is_some_and(|o| o.actor.player == player)
            })
            .collect();
        for index in owned {
            self.cash_bounty_creation(index, Bounty::Science(science));
        }
    }
    /// `Player::doBountyForKill`: the killer's player earns its bounty share of the
    /// victim's build cost (rounded up), shown above the killer.
    pub(super) fn bounty_for_kill(&mut self, killer: u32, victim: usize) {
        let v = self.objects[victim].as_ref().unwrap();
        if self.under_construction_site(v.actor.id) {
            return;
        }
        let (victim_player, template) = (v.actor.player, v.template);
        let Some(k) = self.object(killer) else { return };
        let (player, position) = (k.actor.player, k.position);
        let percent = self
            .construction
            .as_ref()
            .and_then(|c| c.report.players.get(&player))
            .map_or(0.0, |p| p.cash_bounty);
        let cost = self.build_cost(victim_player, template) as f32;
        let bounty = (cost * percent).ceil() as u32;
        if bounty == 0 {
            return;
        }
        let Some(p) = self
            .construction
            .as_mut()
            .and_then(|c| c.report.players.get_mut(&player))
        else {
            return;
        };
        p.money = p.money.wrapping_add(bounty);
        p.earned = p.earned.wrapping_add(bounty);
        self.notices.push(Notice::Cash {
            object: killer,
            player,
            amount: bounty as i32,
            position: [position[0], position[1], position[2] + 10.0],
            scatter: None,
            stealth: false,
            color: Some([255, 255, 0]),
            lose: false,
        });
    }
}

/// `AIPlayer::getPlayerSuperweaponValue`: each object within `radius` (at least four
/// cells) adds its value, weighted from 1 at the center to 0.5 at the edge; a hostile
/// one subtracts five times that. The Real total truncates to an Int.
fn superweapon_value(targets: &[([f32; 2], f32, bool)], center: [f32; 2], radius: f32) -> i32 {
    let radius = radius.max(4.0 * crate::pathfinding::CELL_SIZE);
    let mut cash = 0.0f32;
    for &(p, value, hostile) in targets {
        let (dx, dy) = (center[0] - p[0], center[1] - p[1]);
        let d2 = dx * dx + dy * dy;
        if d2 < radius * radius {
            let factor = 1.0 - d2.sqrt() / (2.0 * radius);
            if hostile {
                cash -= factor * value * 5.0;
            } else {
                cash += factor * value;
            }
        }
    }
    cash as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 16x16 world with a "Gantry" (ID 1, player 2), terrain, pathfinder and partition.
    fn gantry_world(templates: Vec<ThingTemplate>) -> World {
        let s = Scenario {
            schema_version: 2,
            rules: crate::RULES.into(),
            seed: 1,
            tick_limit: 10,
            objects: vec![Setup {
                id: Some(1),
                player: 2,
                unit: "Gantry".into(),
                position: [20.0, 20.0, 0.0],
                angle: 0.0,
                aim_inputs: AimInputs {
                    relative_angle: 0.0,
                    aim_delta: 0.0,
                    preventing_aim: false,
                },
                module_tags: None,
                team: None,
            }],
            ..Default::default()
        };
        let count = templates.len();
        let mut w = World::new(&s, templates.into()).unwrap();
        let terrain = Arc::new(
            crate::terrain::Terrain::new(16, 16, 0, vec![0; 256], vec![0; 32], vec![[15, 15]], 0)
                .unwrap(),
        );
        w.terrain = Some(terrain.clone());
        let water = crate::pathfinding::Water::new(vec![]).unwrap();
        let grid = crate::pathfinding::GroundGrid::new(terrain, water).unwrap();
        w.pathfinder = Some(crate::route::Pathfinder::new(&grid).unwrap());
        w.retained.move_specs = vec![None; count].into();
        let geometry = crate::partition::Geometry {
            shape: crate::partition::Shape::Sphere,
            small: true,
            major: 1.0,
            minor: 1.0,
        };
        w.enable_partition(40.0, &vec![geometry; count]).unwrap();
        w
    }

    /// Source-derived Object::initObject order: a map object whose
    /// UnpauseSpecialPowerUpgrade already fired before its special powers were set up
    /// (the captured Particle Cannon of md_gla03) has its StartsPaused power unpaused.
    #[test]
    fn a_completed_unpause_upgrade_unpauses_a_starts_paused_power() {
        let templates = vec![ThingTemplate {
            name: "Gantry".into(),
            kind_of: vec!["STRUCTURE".into()],
            ..Default::default()
        }];
        let mut w = gantry_world(templates);
        let index = w.index(1).unwrap();
        let o = w.objects[index].as_mut().unwrap();
        o.modules.push(ModuleData::Upgrade {
            tag: "Unpause".into(),
            trigger: crate::upgrade::Trigger {
                triggered_by: vec!["Upgrade_Power".into()],
                conflicts_with: vec![],
                removes: vec![],
                requires_all: false,
            },
            effect: crate::upgrade::Effect::UnpausePower {
                power: "Cannon".into(),
            },
        });
        o.upgraded.push(o.modules.len() - 1);
        let template: Template = serde_json::from_value(serde_json::json!({
            "name": "Cannon", "reload": 0, "shared": false, "science": null
        }))
        .unwrap();
        let spec = Spec {
            modules: vec![("Cannon".into(), true)],
            create: false,
            kinds: vec![Kind::SpecialAbility],
            script_only: vec![false],
        };
        w.enable_special_powers(vec![template], vec![spec], None)
            .unwrap();
        assert_eq!(w.object(1).unwrap().special_powers[0].paused, 0);
    }

    /// Source-derived SpecialPowerModule::getPercentReady: a paused countdown shows the
    /// percent it had when its first pause began (m_pausedPercent), a power paused when
    /// ready shows 0.99999 and is not ready, and resuming credits the paused frames.
    #[test]
    fn a_paused_countdown_holds_its_percent() {
        let templates = vec![ThingTemplate {
            name: "Gantry".into(),
            kind_of: vec!["STRUCTURE".into()],
            ..Default::default()
        }];
        let mut w = gantry_world(templates);
        let template: Template = serde_json::from_value(serde_json::json!({
            "name": "Cannon", "reload": 100, "shared": false, "science": null
        }))
        .unwrap();
        let spec = Spec {
            modules: vec![("Cannon".into(), false)],
            create: false,
            kinds: vec![Kind::SpecialAbility],
            script_only: vec![false],
        };
        w.enable_special_powers(vec![template], vec![spec], None)
            .unwrap();
        let index = w.index(1).unwrap();
        let pause = |w: &mut World, on: bool| {
            let o = w.objects[index].as_ref().unwrap();
            let percent = w.percent_ready(o.actor.player, &o.special_powers[0]);
            let now = w.tick;
            w.objects[index].as_mut().unwrap().special_powers[0].pause(on, now, percent);
        };
        let available = w.object(1).unwrap().special_powers[0].available_on;
        w.tick = available - 75;
        assert_eq!(w.special_power_status(1, "Cannon"), Some((false, 0.25)));
        pause(&mut w, true);
        w.tick += 50;
        assert_eq!(w.special_power_status(1, "Cannon"), Some((false, 0.25)));
        pause(&mut w, true);
        pause(&mut w, false);
        assert_eq!(w.special_power_status(1, "Cannon"), Some((false, 0.25)));
        pause(&mut w, false);
        assert_eq!(w.special_power_status(1, "Cannon"), Some((false, 0.25)));
        w.tick += 75;
        assert_eq!(w.special_power_status(1, "Cannon"), Some((true, 1.0)));
        pause(&mut w, true);
        assert_eq!(w.special_power_status(1, "Cannon"), Some((false, 0.99999)));
    }

    /// Source-derived BuildAssistant::isLocationLegalToBuild: CLEAR_PATH binds only a
    /// builder that is not IMMOBILE, so a command center places a Sneak Attack where
    /// it could never drive; a mobile builder without a locomotor cannot.
    #[test]
    fn an_immobile_builder_skips_the_clear_path_test() {
        use crate::construction as c;
        let templates = vec![
            ThingTemplate {
                name: "Gantry".into(),
                kind_of: vec!["STRUCTURE".into(), "IMMOBILE".into()],
                ..Default::default()
            },
            ThingTemplate {
                name: "Tunnel".into(),
                kind_of: vec!["STRUCTURE".into()],
                ..Default::default()
            },
        ];
        let mut w = gantry_world(templates);
        let spec = c::Spec {
            sciences: vec![],
            geometry: crate::partition::Geometry {
                shape: crate::partition::Shape::Cylinder,
                small: false,
                major: 10.0,
                minor: 10.0,
            },
            height: 10.0,
            cost: 0,
            seconds: 1.0,
            energy: 0,
            energy_bonus: 0,
            allowed: vec![],
            prerequisites: vec![],
            buildable: 0,
            maximum: 0,
            link: None,
            exit_width: 0.0,
            bib_width: 0.0,
            refund: 0,
        };
        w.construction = Some(c::System {
            specs: vec![spec.clone(), spec].into(),
            rules: c::Rules::default(),
            restricted: vec![false; 256].into(),
            map_width: 16,
            map_border: 0,
            report: c::Report {
                players: BTreeMap::new(),
                sites: BTreeMap::new(),
                tasks: BTreeMap::new(),
                pending: Default::default(),
            },
        });
        let at = [80.0, 80.0, 0.0];
        assert_eq!(w.legal_build(2, Some(1), 1, at, 0.0), Ok(()));
        let mut mobile = w.templates.to_vec();
        mobile[0].kind_of.pop();
        w.templates = mobile.into();
        assert_eq!(
            w.legal_build(2, Some(1), 1, at, 0.0),
            Err("construction: no ground mover")
        );
    }

    /// Source-derived BaikonurLaunchPower: fired without a target it opens the
    /// gantry door (DOOR_1_OPENING); fired at a location it creates the
    /// DetonationObject there.
    #[test]
    fn baikonur_launch_opens_the_door_and_detonates_at_the_location() {
        let templates = vec![
            ThingTemplate {
                name: "Gantry".into(),
                kind_of: vec!["STRUCTURE".into()],
                ..Default::default()
            },
            ThingTemplate {
                name: "Detonation".into(),
                ..Default::default()
            },
        ];
        let mut w = gantry_world(templates);
        let template: Template = serde_json::from_value(serde_json::json!({
            "name": "Launch", "reload": 0, "shared": false, "science": null
        }))
        .unwrap();
        let spec = Spec {
            modules: vec![("Launch".into(), false)],
            create: false,
            kinds: vec![Kind::BaikonurLaunch {
                detonation: "Detonation".into(),
            }],
            script_only: vec![false],
        };
        w.enable_special_powers(vec![template], vec![spec, Spec::default()], None)
            .unwrap();
        w.do_special_power(1, "Launch", Target::None, true);
        assert!(w.object(1).unwrap().conditions.launch_door_open);
        w.do_special_power(1, "Launch", Target::At([60.0, 70.0, 0.0], 0.0), true);
        let rocket = w
            .objects()
            .find(|o| w.templates[o.template].name == "Detonation")
            .expect("the detonation object");
        assert_eq!([rocket.position[0], rocket.position[1]], [60.0, 70.0]);
        assert_eq!(rocket.actor.player, 2);
    }
}
