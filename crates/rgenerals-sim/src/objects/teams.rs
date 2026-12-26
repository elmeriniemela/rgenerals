//! TeamPrototype production and Team instance lifecycle (Team.cpp / AIPlayer.cpp).
use super::*;
use crate::teams::{ConditionCopy, Instance, Rules, Spec, System};
use skirmish_ai::economy::Order;

impl World {
    pub fn enable_team_production(&mut self, specs: Vec<Spec>, rules: Rules) -> Result<(), String> {
        let registry = self.players.as_ref().ok_or("teams require players")?;
        if self.tick != 0
            || self.teams.is_some()
            || specs.len() != registry.teams.len()
            || specs
                .iter()
                .enumerate()
                .any(|(i, s)| s.prototype != i || s.units.iter().any(|u| u.min < 0))
            || ![
                rules.seconds,
                rules.poor_rate,
                rules.wealthy_rate,
                rules.resources_to_build,
                rules.max_recruit_distance,
            ]
            .iter()
            .all(|v| v.is_finite() && *v > 0.0)
        {
            return Err("invalid fresh team production setup".into());
        }
        // TeamFactory::initTeam creates singletons inactive; Player::setDefaultTeam
        // activates each player's default team.
        let defaults: Vec<usize> = registry.players.iter().map(|p| p.default_team).collect();
        let instances = registry
            .teams
            .iter()
            .enumerate()
            .map(|(i, t)| Instance {
                prototype: i,
                active: defaults.contains(&i),
                created: defaults.contains(&i),
                removed: !t.singleton,
                generic: [true; 16],
                waypoint: None,
                common_target: None,
                hooks: Default::default(),
                entered_or_exited: false,
                recruitable: None,
                relations: Default::default(),
                player_relations: Default::default(),
                state: String::new(),
            })
            .collect();
        self.teams = Some(Box::new(System {
            conditions: vec![ConditionCopy::default(); specs.len()],
            attack_sets: vec![],
            attack_set_of: vec![None; specs.len()],
            player_team_relations: Default::default(),
            specs,
            rules,
            instances,
        }));
        // Map and start objects joined their team before the first frame; their
        // placement ran team->setActive().
        for o in self.objects.iter_mut().flatten() {
            if let Some(t) = o.team {
                o.set_team_instance(Some(t as u32), &mut self.team_joins);
                let instance = &mut self.teams.as_mut().unwrap().instances[t];
                instance.created |= !instance.active;
                instance.removed = false;
                instance.active = true;
            }
        }
        Ok(())
    }
    pub fn team_system(&self) -> Option<&System> {
        self.teams.as_deref()
    }
    pub fn team_active(&self, id: u32) -> Option<bool> {
        let i = self.object(id)?.team_instance? as usize;
        self.teams
            .as_ref()?
            .instances
            .get(i)
            .map(|t| t.active && !t.removed)
    }
    pub(super) fn assign_team_instance(&mut self, id: u32, instance: u32) {
        let prototype = self.teams.as_ref().unwrap().instances[instance as usize].prototype;
        if let Some(index) = self.index(id) {
            self.join_team(index, prototype);
            self.objects[index]
                .as_mut()
                .unwrap()
                .set_team_instance(Some(instance), &mut self.team_joins);
        }
    }
    /// Object::setTeam: the unit takes the team prototype's initial attitude and, when
    /// the prototype names one, its attack priority set.
    pub(super) fn join_team(&mut self, index: usize, prototype: usize) {
        let attitude = self.players.as_ref().unwrap().teams[prototype].attitude;
        let set = self.prototype_attack_set(prototype);
        let o = self.objects[index].as_mut().unwrap();
        o.team = Some(prototype);
        if let Some(ai) = o.ai.as_mut() {
            ai.set_attitude(attitude);
            if set.is_some() {
                o.attack_info = set;
            }
        }
    }
    /// TeamPrototype::getAttackPriorityName resolved by getAttackInfo.
    pub(super) fn prototype_attack_set(&self, prototype: usize) -> Option<usize> {
        self.teams
            .as_ref()?
            .attack_set_of
            .get(prototype)
            .copied()
            .flatten()
    }
    /// Team::iterate_TeamMemberList: newest member first (setTeam prepends).
    pub(super) fn team_members(&self, instance: u32) -> Vec<u32> {
        let mut members: Vec<&Object> = self
            .objects()
            .filter(|o| o.team_instance == Some(instance))
            .collect();
        members.sort_by_key(|o| std::cmp::Reverse(o.team_joined));
        members.into_iter().map(|o| o.actor.id).collect()
    }
    pub(super) fn team_produced_home(&mut self, id: u32, instance: u32) {
        let system = self.teams.as_ref().unwrap();
        let spec = &system.specs[system.instances[instance as usize].prototype];
        let Some(home) = spec.home else { return };
        let Some(ai) = self.object(id).and_then(|o| o.ai.as_ref()) else {
            return;
        };
        let path = vec![ai.goal_position(), home];
        self.command(id, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
            ai.follow_exit_path(view, id, rng, effects, ctx, path, 0, true, true)
        });
    }
    /// isPossibleToBuildTeam: integer compound cost additions each truncate, then
    /// TeamResourcesToBuild; lack of cash is distinct from missing factories.
    fn possible_team(&self, ai: usize, spec: &Spec, idle: bool) -> (bool, bool) {
        if !spec.unavailable_products.is_empty() {
            return (false, false);
        }
        let mut any_idle = false;
        let mut cost = 0i32;
        for u in &spec.units {
            let Some(t) = self.template_index(&u.name) else {
                continue;
            };
            if self.ai_find_factory(ai, t, true).is_none() {
                return (false, false);
            }
            any_idle |= self.ai_find_factory(ai, t, false).is_some();
            cost = (cost as f32
                + self.construction.as_ref().unwrap().specs[t].cost as f32 * (u.max + u.min) as f32
                    / 2.0) as i32;
        }
        cost = (cost as f32 * self.teams.as_ref().unwrap().rules.resources_to_build) as i32;
        let poor = self.money(self.ai_ref(ai).player) < cost.max(0) as u32;
        (!poor && (!idle || any_idle), poor)
    }
    pub(super) fn build_authored_team(
        &mut self,
        prototype: usize,
        priority: bool,
        mut engine: Option<&mut crate::scripts::Engine>,
    ) {
        let Some(system) = &self.teams else { return };
        let Some(spec) = system.specs.get(prototype).cloned() else {
            return;
        };
        let owner = self.players.as_ref().unwrap().teams[prototype].owner;
        let Some(ai) = self.ai_index(owner) else {
            return;
        };
        if !self.can_build_kind(self.ai_ref(ai).player, false) {
            return;
        }
        let singleton = self.players.as_ref().unwrap().teams[prototype].singleton;
        if priority && singleton && self.objects().any(|o| o.team == Some(prototype)) {
            return;
        }
        if let Some((product, _)) = spec.unavailable_products.first() {
            let note = format!("team: requested product {product} has unsupported movement");
            self.boundary(0, note);
            return;
        }
        let (possible, money) = self.possible_team(ai, &spec, false);
        if !possible && !money {
            return;
        }
        let mut orders = vec![];
        for required in [false, true] {
            for u in &spec.units {
                let Some(template) = self.template_index(&u.name) else {
                    continue;
                };
                let needed = if required { u.min } else { u.max - u.min };
                if !required && needed < 1 {
                    continue;
                }
                orders.insert(
                    0,
                    Order {
                        template,
                        factory: None,
                        gatherer: false,
                        completed: needed == 0,
                        started: self.tick,
                        instance: None,
                        needed,
                        done: 0,
                        required,
                        priority,
                        reinforcement: false,
                        reinforcement_id: None,
                    },
                );
            }
        }
        if orders.is_empty() {
            return;
        }
        // createInactiveTeam executes production actions once without a team; the
        // caller repeats them with the instance. Preserve both calls.
        let instance = self.create_inactive_team(prototype, engine.as_deref_mut());
        for o in &mut orders {
            o.instance = Some(instance);
        }
        if priority {
            self.ai(ai).build_queue.splice(0..0, orders);
        } else {
            self.ai(ai).build_queue.extend(orders);
        }
        self.ai(ai).team_delay = 0;
        if spec.execute_actions {
            if let Some(e) = engine {
                self.team_script_actions_in(e, owner, Some(instance), &spec.condition);
            } else {
                self.team_script_actions(owner, Some(instance), &spec.condition);
            }
        }
    }
    /// TeamFactory::createInactiveTeam: a singleton's instance or a new inactive one;
    /// an executeActions prototype first runs its production condition's actions
    /// without a team.
    pub(super) fn create_inactive_team(
        &mut self,
        prototype: usize,
        engine: Option<&mut crate::scripts::Engine>,
    ) -> u32 {
        let spec = self.teams.as_ref().unwrap().specs[prototype].clone();
        let registry = self.players.as_ref().unwrap();
        let (owner, singleton) = (
            registry.teams[prototype].owner,
            registry.teams[prototype].singleton,
        );
        if spec.execute_actions {
            if let Some(e) = engine {
                self.team_script_actions_in(e, owner, None, &spec.condition);
            } else {
                self.team_script_actions(owner, None, &spec.condition);
            }
        }
        let instance = if singleton {
            prototype as u32
        } else {
            let id = self.teams.as_ref().unwrap().instances.len() as u32;
            self.teams.as_mut().unwrap().instances.push(Instance {
                prototype,
                active: false,
                created: false,
                removed: false,
                generic: [true; 16],
                waypoint: None,
                common_target: None,
                hooks: Default::default(),
                entered_or_exited: false,
                recruitable: None,
                relations: Default::default(),
                player_relations: Default::default(),
                state: String::new(),
            });
            id
        };
        self.teams.as_mut().unwrap().instances[instance as usize].removed = false;
        instance
    }
    /// AIPlayer::recruitSpecificAITeam (RECRUIT_TEAM): a radius below 1 means
    /// 99999. A singleton that has objects is left alone. The new inactive team
    /// recruits up to each unit line's maximum (`tryToRecruit` around the home,
    /// nearest first), sending each recruit home; with recruits it joins the front of
    /// the ready queue, without any it disbands (a singleton stays).
    pub(super) fn recruit_team(
        &mut self,
        engine: &mut crate::scripts::Engine,
        name: &str,
        radius: f32,
    ) {
        let radius = if radius < 1.0 { 99999.0 } else { radius };
        let Some(prototype) = self.players.as_ref().and_then(|r| r.team(name)) else {
            return;
        };
        let Some(spec) = self
            .teams
            .as_ref()
            .and_then(|t| t.specs.get(prototype))
            .cloned()
        else {
            return;
        };
        let registry = self.players.as_ref().unwrap();
        let (owner, singleton) = (
            registry.teams[prototype].owner,
            registry.teams[prototype].singleton,
        );
        let Some(ai) = self.ai_index(owner) else {
            return;
        };
        if singleton && self.objects().any(|o| o.team == Some(prototype)) {
            return;
        }
        let instance = self.create_inactive_team(prototype, Some(engine));
        let home = spec.home.unwrap_or([
            self.ai_ref(ai).base_center[0],
            self.ai_ref(ai).base_center[1],
            0.0,
        ]);
        let mut first = None;
        for u in &spec.units {
            let Some(template) = self.template_index(&u.name) else {
                continue;
            };
            for _ in 0..u.max {
                let Some(id) = self.try_to_recruit(owner, spec.priority, template, home, radius)
                else {
                    break;
                };
                first.get_or_insert(template);
                self.assign_team_instance(id, instance);
                if self.order_held(id, CommandSource::Ai, JetCommand::MoveTo(home)) {
                    continue;
                }
                self.command(id, CommandSource::Ai, |a, v, r, e, _, ctx| {
                    a.move_to_position(v, id, r, e, ctx, home, true, false, CommandSource::Ai)
                });
            }
        }
        match first {
            Some(template) => {
                let order = Order {
                    template,
                    factory: None,
                    gatherer: false,
                    completed: true,
                    started: self.tick,
                    instance: Some(instance),
                    needed: 0,
                    done: 0,
                    required: false,
                    priority: false,
                    reinforcement: false,
                    reinforcement_id: None,
                };
                self.ai(ai).ready_queue.insert(0, order);
            }
            None if !singleton => {
                self.teams.as_mut().unwrap().instances[instance as usize].removed = true;
            }
            None => {}
        }
    }
    pub(super) fn team_production_timer(&mut self, ai: usize) {
        if self.teams.is_none() {
            return;
        }
        let p = self.ai(ai);
        if !p.team_ready {
            p.team_timer -= 1;
            if p.team_timer <= 0 {
                p.team_ready = true;
                p.team_delay = 0;
            }
            if !p.mission {
                p.team_timer = p.team_timer.min(90); // AISkirmishPlayer override
            }
        }
    }
    pub(super) fn select_authored_team(&mut self, ai: usize) -> bool {
        let Some(system) = &self.teams else {
            return false;
        };
        let owner = self.ai_ref(ai).player;
        let prototypes: Vec<_> = system
            .specs
            .iter()
            .filter(|s| self.players.as_ref().unwrap().teams[s.prototype].owner == owner)
            .cloned()
            .collect();
        let mut best = -99999;
        let mut candidates = vec![];
        for spec in prototypes {
            if !self.evaluate_team_production(spec.prototype, owner) {
                continue;
            }
            if let Some((product, _)) = spec.unavailable_products.first() {
                let note = format!("team: product {product} has unsupported movement");
                self.boundary(0, note);
                continue;
            }
            let system = self.teams.as_ref().unwrap();
            let count = system
                .instances
                .iter()
                .filter(|t| !t.removed && t.prototype == spec.prototype)
                .count() as i32;
            if count >= spec.max_instances
                || self.ai_ref(ai).build_queue.iter().any(|o| {
                    o.instance
                        .is_some_and(|id| system.instances[id as usize].prototype == spec.prototype)
                })
                || !self.possible_team(ai, &spec, true).0
            {
                continue;
            }
            if spec.priority > best {
                best = spec.priority;
                candidates.clear();
            }
            if spec.priority == best {
                candidates.push(spec.prototype);
            }
        }
        if self.select_team_to_reinforce(ai, best) {
            return true;
        }
        if candidates.is_empty() {
            return false;
        }
        let chosen = self.random.logic.int(0, candidates.len() as i32 - 1) as usize;
        self.build_authored_team(candidates[chosen], false, None);
        let r = self.teams.as_ref().unwrap().rules.clone();
        let base = self.skirmish.as_ref().unwrap().rules.clone();
        let money = self.money(owner);
        let mut timer = match self.ai(ai).team_seconds {
            Some(seconds) => seconds * 30,
            None => (r.seconds * 30.0) as i32,
        };
        if (money as i64) < base.resources_poor as i64 {
            timer = (timer as f32 / r.poor_rate) as i32;
        } else if (money as i64) > base.resources_wealthy as i64 {
            timer = (timer as f32 / r.wealthy_rate) as i32;
        }
        self.ai(ai).team_ready = false;
        self.ai(ai).team_timer = timer;
        true
    }
    /// Team::tryToRecruit: nearest eligible lower-priority team member within
    /// `radius` (AIData MaxRecruitDistance for team building); the first default-team
    /// candidate overrides the distance limit (the source quirk).
    fn try_to_recruit(
        &self,
        owner: u32,
        priority: i32,
        template: usize,
        origin: [f32; 3],
        radius: f32,
    ) -> Option<u32> {
        let default = self
            .players
            .as_ref()
            .unwrap()
            .player(owner)
            .unwrap()
            .default_team;
        let mut limit = radius.powi(2);
        let mut candidate = None;
        // GameLogic prepends objects; scan newest first.
        for o in self.objects.iter().rev().flatten() {
            let Some(old) = o.team_instance else { continue };
            let old = &self.teams.as_ref().unwrap().instances[old as usize];
            let old_spec = &self.teams.as_ref().unwrap().specs[old.prototype];
            // Team::tryToRecruit: an equivalent template (any Technical chassis).
            if !self.equivalent(o.template, template)
                || o.actor.player != owner
                || !old.active
                || old.removed
                || old_spec.priority >= priority
                // The default team is always recruitable; an explicit setting wins.
                || !old
                    .recruitable
                    .unwrap_or(old.prototype == default || old_spec.recruitable)
                || (o.ai.is_some() && o.unrecruitable)
                || o.held
                || o.actor.health <= 0.0
            {
                continue;
            }
            let d = (origin[0] - o.position[0]).powi(2) + (origin[1] - o.position[1]).powi(2);
            if old.prototype == default && candidate.is_none() {
                candidate = Some(o.actor.id);
                limit = d;
            }
            if d <= limit {
                candidate = Some(o.actor.id);
                limit = d;
            }
        }
        candidate
    }
    pub(super) fn recruit_for_order(&mut self, ai: usize, k: usize) {
        let Some(instance) = self.ai_ref(ai).build_queue[k].instance else {
            return;
        };
        if self.ai_ref(ai).build_queue[k].reinforcement {
            return; // selectTeamToReinforce recruits once, queueUnits only trains.
        }
        let owner = self.ai_ref(ai).player;
        let proto = self.teams.as_ref().unwrap().instances[instance as usize].prototype;
        let spec = self.teams.as_ref().unwrap().specs[proto].clone();
        let home = spec.home.unwrap_or([
            self.ai_ref(ai).base_center[0],
            self.ai_ref(ai).base_center[1],
            0.0,
        ]);
        while !self.ai_ref(ai).build_queue[k].completed {
            let template = self.ai_ref(ai).build_queue[k].template;
            let radius = self.teams.as_ref().unwrap().rules.max_recruit_distance;
            let Some(id) = self.try_to_recruit(owner, spec.priority, template, home, radius) else {
                break;
            };
            self.assign_team_instance(id, instance);
            self.ai(ai).build_queue[k].done += 1;
            self.ai(ai).build_queue[k].completed =
                self.ai_ref(ai).build_queue[k].done >= self.ai_ref(ai).build_queue[k].needed;
            if self.order_held(id, CommandSource::Ai, JetCommand::MoveTo(home)) {
                continue;
            }
            self.command(id, CommandSource::Ai, |a, v, r, e, _, ctx| {
                a.move_to_position(v, id, r, e, ctx, home, true, false, CommandSource::Ai)
            });
        }
    }
    /// selectTeamToReinforce: the last short unit slot with an available factory, in
    /// the first auto-reinforcing prototype above `min` priority with nothing queued,
    /// gets one required unit, recruited near the newest member or else trained.
    fn select_team_to_reinforce(&mut self, ai: usize, min: i32) -> bool {
        let owner = self.ai_ref(ai).player;
        let system = self.teams.as_ref().unwrap();
        let mut best = min;
        let mut chosen = None;
        for spec in &system.specs {
            if self.players.as_ref().unwrap().teams[spec.prototype].owner != owner
                || !spec.reinforce
                || spec.priority <= best
                || self.ai_ref(ai).build_queue.iter().any(|o| {
                    o.instance
                        .is_some_and(|id| system.instances[id as usize].prototype == spec.prototype)
                })
            {
                continue;
            }
            // Team instances are prepended; the oldest match is found last.
            for (id, t) in system.instances.iter().enumerate().rev() {
                if t.prototype != spec.prototype || t.removed {
                    continue;
                }
                let members = self.team_members(id as u32);
                if members.is_empty() {
                    continue;
                }
                for u in spec.units.iter().filter(|u| u.max >= 1) {
                    let Some(template) = self.template_index(&u.name) else {
                        continue;
                    };
                    // Team::countObjectsByThingTemplate: equivalent templates count.
                    let count = members
                        .iter()
                        .filter(|&&m| self.equivalent(self.object(m).unwrap().template, template))
                        .count() as i32;
                    if count < u.max && self.ai_find_factory(ai, template, false).is_some() {
                        chosen = Some((id as u32, template, members[0]));
                        best = spec.priority;
                    }
                }
            }
        }
        let Some((instance, template, newest)) = chosen else {
            return false;
        };
        let started = self.tick;
        self.ai(ai).build_queue.insert(
            0,
            Order {
                template,
                factory: None,
                gatherer: false,
                completed: false,
                started,
                instance: Some(instance),
                needed: 1,
                done: 0,
                required: true,
                priority: false,
                reinforcement: true,
                reinforcement_id: None,
            },
        );
        let origin = self.object(newest).unwrap().position;
        let radius = self.teams.as_ref().unwrap().rules.max_recruit_distance;
        if let Some(unit) = self.try_to_recruit(owner, best, template, origin, radius) {
            self.assign_team_instance(unit, instance);
            let o = &mut self.ai(ai).build_queue[0];
            o.done = 1;
            o.completed = true;
            o.reinforcement_id = Some(unit);
            if !self.order_held(unit, CommandSource::Ai, JetCommand::Idle) {
                self.command(unit, CommandSource::Ai, |a, v, r, e, _, ctx| {
                    a.idle(v, unit, r, e, ctx, false, false, CommandSource::Ai)
                });
            }
        } else {
            self.ai_start_training(ai, 0);
        }
        self.ai(ai).team_delay = 0;
        true
    }
    /// AIUpdateInterface::joinTeam: move to the first other member when it idles;
    /// otherwise copy its goal and re-enter the current state, which the preceding
    /// clear() has already reset, so the newcomer idles (the source quirk).
    fn reinforcement_join_team(&mut self, unit: u32) {
        let Some(o) = self.object(unit) else { return };
        let Some(instance) = o.team_instance else {
            return;
        };
        if Self::effectively_dead(o) || o.ai.is_none() {
            return;
        }
        let other = self
            .team_members(instance)
            .into_iter()
            .rev()
            .filter(|&m| m != unit)
            .find(|&m| self.object(m).is_some_and(|o| o.ai.is_some() && !o.held));
        let target = other
            .map(|m| self.object(m).unwrap())
            .filter(|o| o.ai.as_ref().unwrap().is_idle())
            .map(|o| o.position);
        let cmd = target.map_or(JetCommand::Idle, JetCommand::MoveTo);
        if self.order_held(unit, CommandSource::Ai, cmd) {
            return;
        }
        self.command(unit, CommandSource::Ai, |a, v, r, e, _, ctx| match target {
            Some(p) => a.move_to_position(v, unit, r, e, ctx, p, true, false, CommandSource::Ai),
            None => a.idle(v, unit, r, e, ctx, false, false, CommandSource::Ai),
        });
    }
    pub(super) fn check_authored_teams(&mut self, ai: usize) {
        if self.teams.is_none() {
            return;
        }
        let now = self.tick;
        // checkReadyTeams: each entry in queue order; a started one leaves the queue
        // and the walk restarts from the front.
        let mut k = 0;
        while let Some(entry) = self.ai_ref(ai).ready_queue.get(k).cloned() {
            let Some(id) = entry.instance else {
                k += 1;
                continue;
            };
            let reinforcement = entry.reinforcement.then_some(entry.reinforcement_id);
            let members = match reinforcement {
                Some(unit) => unit
                    .into_iter()
                    .filter(|&u| self.object(u).is_some())
                    .collect(),
                None => self.team_members(id),
            };
            let system = self.teams.as_ref().unwrap();
            let spec = &system.specs[system.instances[id as usize].prototype];
            let all_idle = members.iter().all(|&u| {
                let o = self.object(u).unwrap();
                Self::effectively_dead(o)
                    || o.ai.as_ref().is_none_or(|a| a.state() == Some(ai::AI_IDLE))
            });
            let any_idle = members.iter().any(|&u| {
                self.object(u)
                    .unwrap()
                    .ai
                    .as_ref()
                    .is_some_and(|a| a.state() == Some(ai::AI_IDLE))
            });
            if all_idle
                || (any_idle
                    && spec.execute_actions
                    && self.team_script_has_actions(&spec.condition))
                || now > entry.started.saturating_add(1800)
            {
                self.ai(ai).ready_queue.remove(k);
                match reinforcement {
                    Some(Some(unit)) => self.reinforcement_join_team(unit),
                    Some(None) => {}
                    None => self.activate_instance(id),
                }
                k = 0;
            } else {
                k += 1;
            }
        }
        let mut queued: Vec<u32> = self
            .ai_ref(ai)
            .build_queue
            .iter()
            .filter_map(|o| o.instance)
            .collect();
        queued.dedup();
        for id in queued {
            let system = self.teams.as_ref().unwrap();
            let spec = system.specs[system.instances[id as usize].prototype].clone();
            let orders: Vec<_> = self
                .ai_ref(ai)
                .build_queue
                .iter()
                .filter(|o| o.instance == Some(id))
                .cloned()
                .collect();
            let expired = spec.idle_frames > 0
                && now > orders[0].started.saturating_add(spec.idle_frames as u32);
            let minimum = orders
                .iter()
                .all(|o| !o.required || o.done + i32::from(o.factory.is_some()) >= o.needed);
            let outstanding = orders.iter().any(|o| o.factory.is_some());
            let complete = orders.iter().all(|o| o.completed);
            if expired && !minimum {
                let prototype = system.instances[id as usize].prototype;
                self.ai(ai).build_queue.retain(|o| o.instance != Some(id));
                let owner = self.players.as_ref().unwrap().teams[prototype].owner;
                let default = self
                    .players
                    .as_ref()
                    .unwrap()
                    .player(owner)
                    .unwrap()
                    .default_team as u32;
                for member in self.team_members(id) {
                    self.assign_team_instance(member, default);
                }
                if !self.players.as_ref().unwrap().teams[prototype].singleton {
                    self.teams.as_mut().unwrap().instances[id as usize].removed = true;
                }
                continue;
            }
            if complete || (expired && minimum && !outstanding) {
                self.ai(ai).build_queue.retain(|o| o.instance != Some(id));
                for order in orders.into_iter().rev() {
                    self.ai(ai).ready_queue.insert(0, order);
                }
            } else if spec.execute_actions
                && self.team_members(id).iter().any(|&u| {
                    self.object(u)
                        .unwrap()
                        .ai
                        .as_ref()
                        .is_some_and(|a| a.state() == Some(ai::AI_IDLE))
                })
            {
                let owner = self.ai_ref(ai).player;
                self.team_script_actions(owner, Some(id), &spec.condition);
            }
        }
    }
    pub(super) fn activate_instance(&mut self, id: u32) {
        let t = &mut self.teams.as_mut().unwrap().instances[id as usize];
        if !t.active {
            t.active = true;
            t.created = true;
        }
    }
    /// Team::updateState's onDestroyed check (the living member count changed and fell
    /// to the threshold, once) and onIdle check (idle on two consecutive frames).
    fn update_team_hooks(
        &mut self,
        engine: &mut crate::scripts::Engine,
        owner: u32,
        id: u32,
        spec: &crate::teams::Spec,
    ) {
        let members = self.team_members(id);
        // Enemy sighted / all clear: any living member with an enemy, alive and on
        // the same side of the map edge, within its vision range (2D centers).
        if !spec.on_enemy_sighted.is_empty() || !spec.on_all_clear.is_empty() {
            let mut any_alive = false;
            let mut see = false;
            for &m in &members {
                let o = self.object(m).unwrap();
                if Self::effectively_dead(o) {
                    continue;
                }
                any_alive = true;
                let range = o
                    .vision_range
                    .unwrap_or(self.templates[o.template].vision_range);
                let off = self.off_map(o.position);
                see = self.objects().any(|e| {
                    let (dx, dy) = (e.position[0] - o.position[0], e.position[1] - o.position[1]);
                    e.actor.id != m
                        && self.hostile(o, e)
                        && !Self::effectively_dead(e)
                        && self.off_map(e.position) == off
                        && dx * dx + dy * dy <= range * range
                });
                if see {
                    break;
                }
            }
            let hooks = &mut self.teams.as_mut().unwrap().instances[id as usize].hooks;
            let before = hooks.see_enemy;
            hooks.see_enemy = see;
            let script = if see {
                &spec.on_enemy_sighted
            } else {
                &spec.on_all_clear
            };
            if any_alive && before != see && !script.is_empty() {
                self.run_team_script(engine, owner, id, script);
            }
        }
        if !spec.on_destroyed.is_empty() {
            let units = members
                .iter()
                .filter(|&&m| !Self::effectively_dead(self.object(m).unwrap()))
                .count() as i32;
            let hooks = &mut self.teams.as_mut().unwrap().instances[id as usize].hooks;
            let fire = units != hooks.units && units <= hooks.destroy_threshold;
            hooks.units = units;
            if fire {
                hooks.destroy_threshold = -1; // don't trigger again
                self.run_team_script(engine, owner, id, &spec.on_destroyed);
            }
        }
        if !spec.on_idle.is_empty() {
            let ais: Vec<bool> = members
                .iter()
                .filter_map(|&m| self.object(m))
                .filter(|o| !Self::effectively_dead(o))
                .filter_map(|o| o.ai.as_ref().map(|ai| ai.is_idle()))
                .collect();
            let idle = ais.iter().all(|&i| i);
            let hooks = &mut self.teams.as_mut().unwrap().instances[id as usize].hooks;
            let fire = !ais.is_empty() && idle && hooks.was_idle;
            hooks.was_idle = idle;
            if fire {
                self.run_team_script(engine, owner, id, &spec.on_idle);
            }
        }
    }
    /// Team::notifyTeamOfObjectDeath from Object::onDie: the team's
    /// teamOnUnitDestroyedScript runs at once, or after the running scripts when a
    /// script caused the death.
    pub(super) fn team_unit_died(&mut self, instance: u32) {
        let Some(system) = &self.teams else { return };
        let Some(t) = system.instances.get(instance as usize) else {
            return;
        };
        let script = system.specs[t.prototype].on_unit_destroyed.clone();
        if script.is_empty() {
            return;
        }
        let owner = self.players.as_ref().unwrap().teams[t.prototype].owner;
        match self.scripts.take() {
            Some(mut engine) => {
                self.run_team_script(&mut engine, owner, instance, &script);
                self.scripts = Some(engine);
            }
            None => self.team_unit_deaths.push(instance),
        }
    }
    /// ScriptEngine::updateTeamStates, after ordinary scripts. Empty active
    /// non-singletons are removed; prototypes and identities remain stable.
    pub(super) fn update_authored_team_states(&mut self, engine: &mut crate::scripts::Engine) {
        if self.teams.is_none() {
            return;
        }
        for instance in std::mem::take(&mut self.team_unit_deaths) {
            let t = &self.teams.as_ref().unwrap().instances[instance as usize];
            let script = self.teams.as_ref().unwrap().specs[t.prototype]
                .on_unit_destroyed
                .clone();
            let owner = self.players.as_ref().unwrap().teams[t.prototype].owner;
            self.run_team_script(engine, owner, instance, &script);
        }
        let registry = self.players.as_ref().unwrap();
        let order: Vec<_> = registry
            .players
            .iter()
            .flat_map(|p| {
                registry
                    .teams
                    .iter()
                    .enumerate()
                    .filter(move |(_, t)| t.owner == p.id)
                    .map(|(i, _)| i)
            })
            .collect();
        let mut ids = vec![];
        for prototype in order {
            ids.extend(
                self.teams
                    .as_ref()
                    .unwrap()
                    .instances
                    .iter()
                    .enumerate()
                    .rev()
                    .filter(|(_, t)| t.prototype == prototype)
                    .map(|(id, _)| id),
            );
        }
        for id in ids {
            self.teams.as_mut().unwrap().instances[id].entered_or_exited = false;
            let t = self.teams.as_ref().unwrap().instances[id].clone();
            if t.removed || !t.active {
                continue;
            }
            let spec = self.teams.as_ref().unwrap().specs[t.prototype].clone();
            let owner = self.players.as_ref().unwrap().teams[t.prototype].owner;
            if t.created {
                self.teams.as_mut().unwrap().instances[id].created = false;
                self.run_team_script(engine, owner, id as u32, &spec.on_create);
                if !spec.on_destroyed.is_empty() {
                    // Every member counts here, the dead included.
                    let units = t.hooks.units + self.team_members(id as u32).len() as i32;
                    let threshold = (units as f32 - units as f32 * spec.destroyed_threshold) as i32;
                    let hooks = &mut self.teams.as_mut().unwrap().instances[id].hooks;
                    hooks.units = units;
                    hooks.destroy_threshold = threshold.min(units - 1).max(0);
                }
            }
            self.update_team_hooks(engine, owner, id as u32, &spec);
            if self.team_members(id as u32).is_empty()
                && !self.players.as_ref().unwrap().teams[t.prototype].singleton
            {
                self.teams.as_mut().unwrap().instances[id].removed = true;
                self.team_scripts_destroyed(engine, id as u32);
            }
        }
    }
}
