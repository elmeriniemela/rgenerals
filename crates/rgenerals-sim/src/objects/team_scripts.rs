//! Team-run scripts: Team::updateGenericScripts, the sequential-script queue
//! (ScriptEngine::evaluateAndProgressAllSequentialScripts) and the team conditions
//! and actions the stock attack sequences reach.
use super::*;
use crate::scripts::{Action, Engine, Sequential, TeamAreaTest};

/// ScriptEngine.cpp MAX_SPIN_COUNT.
const MAX_SPIN_COUNT: u32 = 20;
/// ScriptEngine MAX_ATTACK_PRIORITIES (slot 0 is the default set).
const MAX_ATTACK_PRIORITIES: usize = 256;

impl World {
    /// Team::getControllingPlayer.
    pub(super) fn team_owner(&self, instance: u32) -> u32 {
        let prototype = self.teams.as_ref().unwrap().instances[instance as usize].prototype;
        self.players.as_ref().unwrap().teams[prototype].owner
    }
    /// ScriptConditions::evaluateHasUnits: the calling team when it matches,
    /// otherwise any instance of the named prototype. Team::hasAnyUnits ignores
    /// dead/destroyed members, structures, projectiles and mines.
    pub(super) fn team_has_units(&self, engine: &Engine, name: &str) -> bool {
        let has_units = |instance| {
            self.objects().any(|o| {
                let t = &self.templates[o.template];
                o.team_instance == Some(instance)
                    && !Self::effectively_dead(o)
                    && !self.pending_destroy.contains(&o.actor.id)
                    && !["STRUCTURE", "PROJECTILE", "MINE"]
                        .iter()
                        .any(|k| t.is_kind_of(k))
            })
        };
        let Some(registry) = &self.players else {
            return false;
        };
        let Some(system) = &self.teams else {
            return false;
        };
        let calling = self.script_team(engine, "<This Team>");
        if name == "<This Team>" {
            return calling.is_some_and(has_units);
        }
        if let Some(team) = calling
            && registry.teams[system.instances[team as usize].prototype].name == name
        {
            return has_units(team);
        }
        let Some(prototype) = registry.team(name) else {
            return false;
        };
        system
            .instances
            .iter()
            .enumerate()
            .any(|(i, t)| t.prototype == prototype && !t.removed && has_units(i as u32))
    }
    /// Team::getTeamAsAIGroup: members with an AI, structures and always-selectables.
    pub(super) fn team_group(&self, instance: u32) -> Vec<u32> {
        self.team_members(instance)
            .into_iter()
            .filter(|&id| {
                let o = self.object(id).unwrap();
                let t = &self.templates[o.template];
                o.ai.is_some() || t.is_kind_of("STRUCTURE") || t.is_kind_of("ALWAYS_SELECTABLE")
            })
            .collect()
    }
    /// AIGroup::getCenter: members with an AI that are not riders, else all
    /// non-riders.
    pub(super) fn group_center(&self, group: &[u32]) -> Option<[f32; 3]> {
        let average = |ids: Vec<&Object>| {
            let n = ids.len() as f32;
            (!ids.is_empty()).then(|| {
                let mut c = [0.0; 3];
                for o in ids {
                    (0..3).for_each(|i| c[i] += o.position[i]);
                }
                c.map(|v| v / n)
            })
        };
        let members: Vec<&Object> = group
            .iter()
            .map(|&id| self.object(id).unwrap())
            .filter(|o| !o.held)
            .collect();
        let with_ai = members.iter().copied().filter(|o| o.ai.is_some()).collect();
        average(with_ai).or_else(|| average(members))
    }
    /// The object's team's AI group (`getTeamAsAIGroup`).
    fn object_team_group(&self, id: u32) -> Option<Vec<u32>> {
        let instance = self.object(id)?.team_instance?;
        self.teams.as_ref()?;
        Some(self.team_group(instance))
    }
    /// Team::getCurrentWaypoint of the object's team.
    pub(super) fn team_waypoint(&self, id: u32) -> Option<usize> {
        let instance = self.object(id)?.team_instance?;
        self.teams.as_ref()?.instances[instance as usize].waypoint
    }
    /// Team::setCurrentWaypoint on the object's team.
    pub(super) fn set_team_waypoint(&mut self, id: u32, waypoint: Option<usize>) {
        let Some(instance) = self.object(id).and_then(|o| o.team_instance) else {
            return;
        };
        if let Some(t) = self.teams.as_mut() {
            t.instances[instance as usize].waypoint = waypoint;
        }
    }
    /// AIGroup::getSpeed (the slowest mobile, non-rider member's current locomotor)
    /// and getCenter of the team group.
    pub(super) fn team_group_motion(&self, id: u32) -> Option<(f32, [f32; 3])> {
        let group = self.object_team_group(id)?;
        let mut speed = 9_999_999_999.9_f32;
        for &member in &group {
            let o = self.object(member).unwrap();
            if self.templates[o.template].is_kind_of("IMMOBILE") || o.held || o.ai.is_none() {
                continue;
            }
            if let Some(loco) = self.locomotors.get(&member) {
                speed = speed.min(loco.max_speed(self.movement_damaged(member)));
            }
        }
        Some((speed, self.group_center(&group)?))
    }
    /// A skirmish AI player's team group center and its arrival distance (count ×
    /// SkirmishGroupFudgeDistance).
    pub(super) fn skirmish_team_arrival(&self, id: u32) -> Option<([f32; 3], f32)> {
        let player = self.object(id)?.actor.player;
        self.ai_index(player)?;
        let group = self.object_team_group(id)?;
        let center = self.group_center(&group).unwrap_or([0.0; 3]);
        Some((
            center,
            group.len() as f32 * self.group_config.skirmish_fudge,
        ))
    }
    /// AIGroup::isIdle: every member with an AI is idle or effectively dead.
    fn group_idle(&self, group: &[u32]) -> bool {
        group.iter().all(|&id| {
            let o = self.object(id).unwrap();
            o.ai.as_ref().is_none_or(|ai| ai.is_idle()) || World::effectively_dead(o)
        })
    }
    /// AIGroup::isGroupAiDead (an empty group is dead).
    fn group_dead(&self, group: &[u32]) -> bool {
        group
            .iter()
            .all(|&id| World::effectively_dead(self.object(id).unwrap()))
    }
    /// Player::update's Team::updateGenericScripts for each of the player's team
    /// instances, prototypes in order and newest instance first. A hook evaluates its
    /// conditions without the active, difficulty or delay checks; a missing script
    /// is never tried again and a one-shot hook stops after it fires.
    pub(super) fn update_generic_team_scripts(&mut self, player: u32) {
        let (Some(registry), Some(system)) = (self.players.as_ref(), self.teams.as_ref()) else {
            return;
        };
        let instances: Vec<u32> = (0..registry.teams.len())
            .filter(|&p| registry.teams[p].owner == player)
            .flat_map(|p| {
                system
                    .instances
                    .iter()
                    .enumerate()
                    .rev()
                    .filter(move |(_, t)| t.prototype == p && !t.removed)
                    .map(|(i, _)| i as u32)
            })
            .collect();
        let Some(mut engine) = self.scripts.take() else {
            return;
        };
        for instance in instances {
            let prototype = self.teams.as_ref().unwrap().instances[instance as usize].prototype;
            let hooks = self.teams.as_ref().unwrap().specs[prototype]
                .generic_hooks
                .clone();
            for (slot, name) in hooks.iter().enumerate().take(16) {
                let team = &self.teams.as_ref().unwrap().instances[instance as usize];
                if !team.generic[slot] {
                    continue;
                }
                let script = (!name.is_empty())
                    .then(|| engine.find_script(name))
                    .flatten()
                    .map(|at| engine.script(at).clone());
                let Some(script) = script else {
                    self.teams.as_mut().unwrap().instances[instance as usize].generic[slot] = false;
                    continue;
                };
                let saved = engine.calling_team.replace(instance);
                let value = self.evaluate_script_terms(&mut engine, player, &script);
                if value == Some(true) {
                    if script.one_shot {
                        self.teams.as_mut().unwrap().instances[instance as usize].generic[slot] =
                            false;
                    }
                    engine.fired.push((self.tick, player, script.name.clone()));
                    self.execute_actions(&mut engine, player, &script.actions);
                }
                engine.calling_team = saved;
            }
        }
        self.scripts = Some(engine);
    }
    /// evaluateAndProgressAllSequentialScripts for team sequences: a step runs when
    /// the team's group is idle, and further steps run in the same frame while the
    /// group stays idle (up to the spin limit). A finished script loops or ends.
    pub(super) fn update_sequential_scripts(&mut self, engine: &mut Engine) {
        let mut i = 0;
        let mut last = usize::MAX;
        let mut spin = 0;
        while i < engine.sequential.len() {
            spin = if i == last { spin + 1 } else { 0 };
            if spin > MAX_SPIN_COUNT {
                i += 1;
                continue;
            }
            last = i;
            let (team, object) = (engine.sequential[i][0].team, engine.sequential[i][0].object);
            let owner = match object {
                Some(id) => match self.object(id) {
                    Some(o) => o.actor.player,
                    // A destroyed unit's head is cleaned up; its later scripts stay.
                    None => {
                        engine.sequential[i].remove(0);
                        if engine.sequential[i].is_empty() {
                            engine.sequential.remove(i);
                        }
                        continue;
                    }
                },
                None => self.team_owner(team),
            };
            let current = if self.ai_index(owner).is_some() {
                owner
            } else {
                0
            };
            let wait = engine.sequential[i][0].frames_to_wait;
            let idle = match object {
                Some(id) => match &self.object(id).unwrap().ai {
                    Some(ai) => ai.is_idle(),
                    // Without an AI the unit's sequence never advances.
                    None => {
                        i += 1;
                        continue;
                    }
                },
                None => self.group_idle(&self.team_group(team)),
            };
            if !(idle && wait < 1 || wait == 0) {
                if wait > 0 {
                    engine.sequential[i][0].frames_to_wait -= 1;
                }
                i += 1;
                continue;
            }
            let seq = &mut engine.sequential[i][0];
            if seq.hold {
                seq.hold = false;
            } else {
                seq.current += 1;
            }
            let (at, step) = (seq.script, seq.current as usize);
            let action = engine.script(at).actions.get(step).cloned();
            let Some(action) = action else {
                // The loop's copy joins this chain before its head is cleaned up.
                let finished = engine.sequential[i][0].clone();
                if finished.loops != 0 {
                    let loops = if finished.loops == -1 {
                        -1
                    } else {
                        finished.loops - 1
                    };
                    engine.append_sequential(Sequential {
                        loops,
                        frames_to_wait: -1,
                        ..finished
                    });
                }
                engine.sequential[i].remove(0);
                if engine.sequential[i].is_empty() {
                    engine.sequential.remove(i);
                }
                continue;
            };
            engine.condition_team = object.is_none().then_some(team);
            engine.sequential[i][0].frames_to_wait = -1;
            let hold = match &action {
                // evaluateSkirmishCommandButtonIsReady(all): hold the step until ready.
                Action::WaitForCommandButtonAll {
                    team: t,
                    button,
                    all,
                } => Some(!self.team_command_button_ready(engine, t, button, *all)),
                Action::WaitForNotContained { team: t, all } => {
                    Some(self.team_contained(engine, t, *all))
                }
                _ => None,
            };
            if hold == Some(true) {
                engine.sequential[i][0].hold = true;
                i += 1;
                continue;
            }
            if hold.is_none() {
                self.execute_actions(engine, current, std::slice::from_ref(&action));
            }
            if let Some(id) = object {
                let o = self.object(id);
                if !o.is_some_and(|o| o.ai.as_ref().is_some_and(|ai| ai.is_idle())) {
                    i += 1;
                } else if o.is_some_and(World::effectively_dead) {
                    engine.sequential.remove(i);
                }
                continue;
            }
            // The group is rebuilt: the action may have changed its members.
            let group = self.team_group(team);
            if !self.group_idle(&group) {
                i += 1;
            } else if self.group_dead(&group) {
                engine.sequential.remove(i);
            }
        }
    }
    /// ScriptEngine::notifyOfTeamDestruction.
    pub(super) fn team_scripts_destroyed(&mut self, engine: &mut Engine, instance: u32) {
        engine
            .sequential
            .retain(|c| c[0].object.is_some() || c[0].team != instance);
        if engine.calling_team == Some(instance) {
            engine.calling_team = None;
        }
        if engine.condition_team == Some(instance) {
            engine.condition_team = None;
        }
    }
    /// The TEAM_*_AREA_* conditions (Team::allInside, someInsideSomeOutside,
    /// didPartialEnter, didAllEnter, didPartialExit, didAllExit). Members considered
    /// are alive, not inert, and have a locomotor surface in `surfaces` (an object
    /// without an AI counts as ground). The enter and exit tests also need the team's
    /// m_enteredOrExited since its last updateState. A missing team or area answers
    /// false, so OUTSIDE_AREA_ENTIRELY is true.
    pub(super) fn team_area(
        &self,
        engine: &Engine,
        current: u32,
        team: &str,
        area: &str,
        surfaces: i32,
        test: TeamAreaTest,
    ) -> bool {
        let found = self
            .script_team(engine, team)
            .zip(self.qualified_trigger_area(current, area));
        let Some((instance, area)) = found else {
            return test == TeamAreaTest::OutsideEntirely;
        };
        // locoSetMatches: bit 1 is ground, bit 2 becomes LOCOMOTORSURFACE_AIR.
        let wanted = (surfaces as u32 & 1) | ((surfaces as u32 & 2) << 2);
        let members: Vec<&Object> = self
            .team_members(instance)
            .into_iter()
            .map(|id| self.object(id).unwrap())
            .filter(|o| {
                let valid = match &o.ai {
                    Some(ai) => ai.motion().map_or(0, |m| m.mover.surfaces),
                    None => crate::pathfinding::LOCOMOTORSURFACE_GROUND,
                };
                valid & wanted != 0
                    && !World::effectively_dead(o)
                    && !self.templates[o.template].is_kind_of("INERT")
            })
            .collect();
        let inside = |o: &&Object| o.triggers.inside(area);
        let entered = |o: &&Object| o.triggers.entered(area, self.tick);
        let exited = |o: &&Object| o.triggers.exited(area, self.tick);
        let changed = self.teams.as_ref().unwrap().instances[instance as usize].entered_or_exited;
        match test {
            TeamAreaTest::InsidePartially => members.iter().any(inside),
            TeamAreaTest::InsideEntirely => !members.is_empty() && members.iter().all(inside),
            TeamAreaTest::OutsideEntirely => !members.iter().any(inside),
            TeamAreaTest::EnteredPartially => changed && members.iter().any(entered),
            TeamAreaTest::EnteredEntirely => {
                changed
                    && members.iter().any(entered)
                    && members.iter().all(|o| entered(o) || inside(o))
            }
            TeamAreaTest::ExitedPartially => changed && members.iter().any(exited),
            TeamAreaTest::ExitedEntirely => {
                changed
                    && members.iter().any(exited)
                    && !members.iter().any(|o| !exited(o) && inside(o))
            }
        }
    }
    /// Object::getStatusBits().testForAny for one status.
    pub(super) fn has_status(&self, o: &Object, status: crate::scripts::ObjectStatus) -> bool {
        use crate::scripts::ObjectStatus;
        match status {
            ObjectStatus::Firing => o.ai.as_ref().is_some_and(|ai| ai.firing()),
            ObjectStatus::Attacking => o.ai.as_ref().is_some_and(|ai| ai.attacking()),
            ObjectStatus::CarBomb => o.car_bomb,
            ObjectStatus::Destroyed => false,
            ObjectStatus::Sold => o.sold,
            ObjectStatus::UnderConstruction => self.under_construction_site(o.actor.id),
            ObjectStatus::Aflame => o.flame.aflame,
            ObjectStatus::Burned => o.flame.burned,
            ObjectStatus::Wet => o.wet,
            ObjectStatus::Stealthed => o.stealthed,
            ObjectStatus::Detected => self.detected(o.actor.id),
            ObjectStatus::Parachuting => self.parachuting(o.actor.id),
        }
    }
    /// evaluateTeamHasObjectStatus: some (or every) member has the status.
    pub(super) fn team_has_status(
        &self,
        engine: &Engine,
        team: &str,
        status: crate::scripts::ObjectStatus,
        all: bool,
    ) -> bool {
        let Some(instance) = self.script_team(engine, team) else {
            return false;
        };
        let has = |id: u32| self.has_status(self.object(id).unwrap(), status);
        let members = self.team_members(instance);
        if all {
            members.into_iter().all(has)
        } else {
            members.into_iter().any(has)
        }
    }
    /// updateTeamSetAttitude: AIGroup::setAttitude on the team's group.
    pub(super) fn team_set_attitude(&mut self, engine: &Engine, team: &str, attitude: i32) {
        let Some(instance) = self.script_team(engine, team) else {
            return;
        };
        for id in self.team_group(instance) {
            let index = self.index(id).unwrap();
            if let Some(ai) = self.objects[index].as_mut().unwrap().ai.as_mut() {
                ai.set_attitude(attitude as i8);
            }
        }
    }
    /// doTeamStopSequentialScript: removeAllSequentialScripts.
    pub(super) fn team_stop_sequential(&mut self, engine: &mut Engine, team: &str) {
        if let Some(instance) = self.script_team(engine, team) {
            engine
                .sequential
                .retain(|c| c[0].object.is_some() || c[0].team != instance);
        }
    }
    /// doUnitStartSequentialScript: unlike a team's, the unit is not made idle first.
    pub(super) fn unit_start_sequential(
        &mut self,
        engine: &mut Engine,
        unit: &str,
        script: &str,
        loops: i32,
    ) {
        let Some(id) = self.unit_named(unit).map(|o| o.actor.id) else {
            return;
        };
        let Some(at) = engine.find_script(script) else {
            return;
        };
        engine.append_sequential(Sequential {
            team: u32::MAX,
            object: Some(id),
            script: at,
            loops,
            current: -1,
            hold: false,
            frames_to_wait: -1,
        });
    }
    /// doUnitStopSequentialScript: removeAllSequentialScripts(obj).
    pub(super) fn unit_stop_sequential(&mut self, engine: &mut Engine, unit: &str) {
        if let Some(id) = self.unit_named(unit).map(|o| o.actor.id) {
            engine.sequential.retain(|c| c[0].object != Some(id));
        }
    }
    /// evaluateSkirmishCommandButtonIsReady(all): every member the button applies to
    /// (it has the button's special power, or the button is an upgrade button) has it
    /// ready (CommandButton::isReady); false for a missing team or button.
    pub(super) fn team_command_button_ready(
        &mut self,
        engine: &Engine,
        team: &str,
        button: &str,
        all: bool,
    ) -> bool {
        let Some(instance) = self.script_team(engine, team) else {
            return false;
        };
        let Some(button) = self.retained.command_buttons.get(button).cloned() else {
            return false;
        };
        for id in self.team_members(instance) {
            let has_power =
                |o: &Object, power: &String| o.special_powers.iter().any(|t| &t.power == power);
            match (&button.special_power, &button.upgrade) {
                (Some(power), _) if !has_power(self.object(id).unwrap(), power) => continue,
                (None, None) => continue,
                _ => {}
            }
            let power_ready = button
                .special_power
                .as_ref()
                .is_some_and(|power| self.special_power_module_ready(id, power));
            let ready = power_ready
                || button.upgrade.as_ref().is_some_and(|upgrade| {
                    self.affected_by_upgrade(id, upgrade)
                        && !self.object(id).unwrap().object_upgrades.contains(upgrade)
                });
            if ready != all {
                return ready;
            }
        }
        all
    }
    /// doTeamStartSequentialScript: the team idles so the sequence can start.
    pub(super) fn team_start_sequential(
        &mut self,
        engine: &mut Engine,
        team: &str,
        script: &str,
        loops: i32,
    ) {
        let Some(instance) = self.script_team(engine, team) else {
            return;
        };
        let Some(at) = engine.find_script(script) else {
            return;
        };
        for id in self.team_group(instance) {
            let o = self.object(id).unwrap();
            if o.ai.is_none() {
                continue;
            }
            let projectile = self.templates[o.template].is_kind_of("PROJECTILE");
            if self.order_held(id, CommandSource::Script, JetCommand::Idle) {
                continue;
            }
            self.command(
                id,
                CommandSource::Script,
                |ai, view, rng, effects, data, ctx| {
                    let ModuleData::AiUpdate {
                        forbid_player_commands,
                        ..
                    } = *data
                    else {
                        unreachable!()
                    };
                    ai.idle(
                        view,
                        id,
                        rng,
                        effects,
                        ctx,
                        projectile,
                        forbid_player_commands,
                        CommandSource::Script,
                    )
                },
            );
        }
        engine.append_sequential(Sequential {
            team: instance,
            object: None,
            script: at,
            loops,
            current: -1,
            hold: false,
            frames_to_wait: -1,
        });
    }
    /// doLoadAllTransports: PartitionSolver's PREFER_FAST_SOLUTION places the members
    /// by TransportSlotCount, largest first, each into the first transport (by
    /// capacity, largest first) with room left; riders already inside still count as
    /// room. Placed members with an AI enter their transport.
    pub(super) fn team_load_transports(&mut self, engine: &Engine, team: &str) {
        let Some(instance) = self.script_team(engine, team) else {
            return;
        };
        let (mut units, mut spaces) = (vec![], vec![]);
        for id in self.team_members(instance) {
            let o = self.object(id).unwrap();
            let t = &self.templates[o.template];
            if !t.is_kind_of("TRANSPORT") {
                units.push((id, t.transport_slots));
            } else if let Some(data) = Self::transport_data_of(o) {
                spaces.push((id, data.slots));
            }
        }
        // MSVC's std::sort is an insertion sort below 33 elements: stable.
        units.sort_by_key(|u| std::cmp::Reverse(u.1));
        spaces.sort_by_key(|s| std::cmp::Reverse(s.1));
        for (unit, slots) in units {
            let Some(space) = spaces.iter_mut().find(|s| slots <= s.1) else {
                continue;
            };
            space.1 -= slots;
            let transport = space.0;
            let o = self.object(unit).unwrap();
            if o.ai.is_none() {
                continue;
            }
            let mobile = self.is_mobile(o);
            self.command(
                unit,
                CommandSource::Script,
                |ai, view, rng, effects, _, ctx| {
                    ai.enter_object(
                        view,
                        unit,
                        rng,
                        effects,
                        ctx,
                        transport,
                        mobile,
                        CommandSource::Script,
                    )
                },
            );
        }
    }
    /// The waypoint of `path` + the skirmish enemy's start (1-based) closest to the
    /// team's average position.
    fn approach_waypoint(&self, current: u32, instance: u32, path: &str) -> Option<usize> {
        let members = self.team_members(instance);
        if members.is_empty() {
            return None;
        }
        let mut pos = [0.0; 3];
        for &id in &members {
            let p = self.object(id).unwrap().position;
            for (v, p) in pos.iter_mut().zip(p) {
                *v += p;
            }
        }
        for v in &mut pos {
            *v /= members.len() as f32;
        }
        let enemy = (current != 0)
            .then(|| self.skirmish_enemy(current))
            .flatten()?;
        let start = self
            .players
            .as_ref()
            .and_then(|r| r.player(enemy))
            .map_or(0, |p| p.start_index.unwrap_or(0) as i32 + 1);
        self.closest_waypoint_on_path(pos, &format!("{path}{start}"))
    }
    /// doTeamMoveToSkirmishApproachPath: groupMoveToPosition(CMD_FROM_SCRIPT) to the
    /// approach waypoint.
    pub(super) fn team_move_to_approach_path(
        &mut self,
        engine: &Engine,
        current: u32,
        team: &str,
        path: &str,
    ) {
        let Some(instance) = self.script_team(engine, team) else {
            return;
        };
        let Some(waypoint) = self.approach_waypoint(current, instance, path) else {
            return;
        };
        let goal = self.waypoint_location(waypoint);
        self.team_group_move(instance, goal);
    }
    /// getTeamAsAIGroup then groupMoveToPosition(CMD_FROM_SCRIPT).
    pub(super) fn team_group_move(&mut self, instance: u32, goal: [f32; 3]) {
        // groupMoveToPosition skips immobile members and those without an AI.
        let group: Vec<u32> = self
            .team_group(instance)
            .into_iter()
            .filter(|&id| {
                let o = self.object(id).unwrap();
                o.ai.is_some() && !self.templates[o.template].is_kind_of("IMMOBILE")
            })
            .collect();
        if !group.is_empty() {
            self.group_move_to_position(&group, goal, CommandSource::Script);
        }
    }
    /// doTeamWander: each member with an AI takes SET_WANDER and wanders from its
    /// closest waypoint on the path; a member without one ends the action.
    /// doTeamPanic (`panic`) does the same with SET_PANIC and aiPanic.
    pub(super) fn team_wander(&mut self, engine: &Engine, team: &str, path: &str, panic: bool) {
        let Some(instance) = self.script_team(engine, team) else {
            return;
        };
        for id in self.team_members(instance) {
            let Some(index) = self.index(id) else {
                continue;
            };
            let o = self.objects[index].as_ref().unwrap();
            if o.ai.is_none() {
                continue;
            }
            let Some(waypoint) = self.closest_waypoint_on_path(o.position, path) else {
                return;
            };
            let mobile = self.is_mobile(o);
            if panic {
                let _ = self.choose_set(index, LOCOMOTORSET_PANIC);
            } else {
                self.choose_set(index, mob::LOCOMOTORSET_WANDER)
                    .expect("validated locomotor set");
            }
            self.command(
                id,
                CommandSource::Script,
                |ai, view, rng, effects, _, ctx| {
                    let source = CommandSource::Script;
                    if panic {
                        ai.panic(view, id, rng, effects, ctx, waypoint, mobile, source)
                    } else {
                        ai.wander(view, id, rng, effects, ctx, waypoint, mobile, source)
                    }
                },
            );
        }
    }
    /// doTeamFollowSkirmishApproachPath: the approach waypoint, then
    /// checkBridges and groupFollowWaypointPath(AsTeam)(CMD_FROM_SCRIPT) for every
    /// member with an AI.
    pub(super) fn team_follow_approach_path(
        &mut self,
        engine: &Engine,
        current: u32,
        team: &str,
        path: &str,
        as_team: bool,
    ) {
        let Some(instance) = self.script_team(engine, team) else {
            return;
        };
        let Some(waypoint) = self.approach_waypoint(current, instance, path) else {
            return;
        };
        let group = self.team_group(instance);
        if let Some(&first) = self.team_members(instance).first() {
            self.check_bridges(current, first, waypoint);
        }
        for id in group {
            let o = self.object(id).unwrap();
            if o.ai.is_none() {
                continue;
            }
            let mobile = self.is_mobile(o);
            if self.order_held(
                id,
                CommandSource::Script,
                JetCommand::FollowWaypoints(waypoint, as_team, false),
            ) {
                continue;
            }
            self.command(
                id,
                CommandSource::Script,
                |ai, view, rng, effects, _, ctx| {
                    ai.follow_waypoint_path(
                        view,
                        id,
                        rng,
                        effects,
                        ctx,
                        waypoint,
                        false,
                        as_team,
                        false,
                        mobile,
                        CommandSource::Script,
                    )
                },
            );
        }
    }
    /// AISkirmishPlayer::checkBridges (mission AIPlayers and humans find nothing): along
    /// the path from `waypoint`, the first waypoint `unit` cannot reach on terrain
    /// whose separation a destroyed bridge would join queues that bridge for repair
    /// (repairStructure).
    fn check_bridges(&mut self, current: u32, unit: u32, waypoint: usize) {
        if self
            .ai_index(current)
            .is_none_or(|i| self.ai_ref(i).mission)
        {
            return;
        }
        let Some(mover) = self.index(unit).and_then(|i| self.mover(i)) else {
            return;
        };
        let (Some(finder), Some(terrain)) = (&self.pathfinder, &self.terrain) else {
            return;
        };
        let from = self.object(unit).unwrap().position;
        let mut seen = vec![false; self.waypoints.len()];
        let mut way = Some(waypoint);
        while let Some(w) = way.filter(|&w| !std::mem::replace(&mut seen[w], true)) {
            let to = self.waypoint_location(w);
            way = self.waypoints[w].links.first().copied();
            if finder.quick_does_path_exist(mover.surfaces, from, to) {
                continue;
            }
            let Some(layer) = finder.find_broken_bridge(mover.surfaces, from, to) else {
                continue;
            };
            let bridge = terrain
                .bridges()
                .iter()
                .position(|b| b.layer == layer)
                .and_then(|k| self.bridge_infos.get(k))
                .map_or(0, |b| b.object);
            self.ai_repair_structure(current, bridge);
            return;
        }
    }
    /// ScriptEngine::setPriorityThing: the set (created on first use, at most 255
    /// named) gives `priority` to the template or to each template of the list. A
    /// single name that is not a loaded template does nothing.
    pub(super) fn set_attack_priority_thing(
        &mut self,
        engine: &Engine,
        set: &str,
        types: &str,
        priority: i32,
    ) {
        let list = engine.object_lists.iter().any(|l| l.0 == types);
        if !list && self.template_index(types).is_none() {
            return;
        }
        let Some(i) = self.attack_set_index(set) else {
            return;
        };
        let system = self.teams.as_mut().unwrap();
        for name in engine.types(types) {
            system.attack_sets[i].priorities.insert(name, priority);
        }
    }
    /// ScriptActions::updateTeamAttackPrioritySet: a named set becomes the prototype's
    /// (for later members); every member with an AI takes it (an unknown name: the
    /// default set).
    pub(super) fn team_apply_attack_priority_set(
        &mut self,
        engine: &Engine,
        team: &str,
        set: &str,
    ) {
        let Some(instance) = self.script_team(engine, team) else {
            return;
        };
        let system = self.teams.as_mut().unwrap();
        let named = system.attack_sets.iter().position(|s| s.name == set);
        if named.is_some() {
            let prototype = system.instances[instance as usize].prototype;
            system.attack_set_of[prototype] = named;
        }
        for id in self.team_members(instance) {
            let index = self.index(id).unwrap();
            let o = self.objects[index].as_mut().unwrap();
            if o.ai.is_some() {
                o.attack_info = named;
            }
        }
    }
    /// ScriptEngine::setPriorityKind: every template of the KindOf gets the priority
    /// in the named set (created when there is room).
    pub(super) fn set_attack_priority_kind(&mut self, set: &str, kind: &str, priority: i32) {
        let names: Vec<String> = self
            .templates
            .iter()
            .filter(|t| t.is_kind_of(kind))
            .map(|t| t.name.clone())
            .collect();
        let Some(i) = self.attack_set_index(set) else {
            return;
        };
        let system = self.teams.as_mut().unwrap();
        for name in names {
            system.attack_sets[i].priorities.insert(name, priority);
        }
    }
    /// findAttackInfo(name, true): the named set, created while there is room.
    pub(super) fn attack_set_index(&mut self, set: &str) -> Option<usize> {
        let system = self.teams.as_mut()?;
        match system.attack_sets.iter().position(|s| s.name == set) {
            Some(i) => Some(i),
            None if system.attack_sets.len() < MAX_ATTACK_PRIORITIES - 1 => {
                system.attack_sets.push(crate::teams::AttackPriority {
                    name: set.into(),
                    default: crate::teams::AttackPriority::DEFAULT,
                    priorities: Default::default(),
                });
                Some(system.attack_sets.len() - 1)
            }
            None => None,
        }
    }
    /// updateNamedAttackPrioritySet: a unit with an AI takes the named set (an
    /// unknown name: the default set).
    pub(super) fn named_apply_attack_priority_set(&mut self, unit: &str, set: &str) {
        let named = self
            .teams
            .as_ref()
            .and_then(|s| s.attack_sets.iter().position(|s| s.name == set));
        let Some(id) = self.unit_named(unit).map(|o| o.actor.id) else {
            return;
        };
        let index = self.index(id).unwrap();
        let o = self.objects[index].as_mut().unwrap();
        if o.ai.is_some() {
            o.attack_info = named;
        }
    }
    /// doAttack (TEAM_ATTACK_TEAM: groupAttackTeam over the team's group) and
    /// doNamedAttackTeam (the unit with the normal locomotor set): each AI's
    /// aiAttackTeam(CMD_FROM_SCRIPT), AI_ATTACK_SQUAD against the victim team's
    /// members.
    pub(super) fn attack_team_order(
        &mut self,
        engine: &Engine,
        attacker: &str,
        named: bool,
        victim: &str,
    ) {
        let attackers = if named {
            if self.unit_named(attacker).is_none() || self.script_team(engine, victim).is_none() {
                return;
            }
            self.script_unit_normal(attacker).into_iter().collect()
        } else {
            match self.script_team(engine, attacker) {
                Some(i) => self.team_group(i),
                None => return,
            }
        };
        let Some(victims) = self.script_team(engine, victim) else {
            return;
        };
        for id in attackers {
            if self.object(id).unwrap().ai.is_none()
                || self.order_held(id, CommandSource::Script, JetCommand::AttackTeam(victims))
            {
                continue;
            }
            self.attack_team_command(id, victims);
        }
    }
    /// aiAttackTeam(CMD_FROM_SCRIPT) against the victim team's members.
    pub(super) fn attack_team_command(&mut self, id: u32, victims: u32) {
        let squad = self.team_members(victims);
        self.command(
            id,
            CommandSource::Script,
            |ai, view, rng, effects, _, ctx| {
                ai.attack_team(view, id, rng, effects, ctx, squad, CommandSource::Script)
            },
        );
    }
    /// aiAttackArea(CMD_FROM_SCRIPT) of a trigger area.
    pub(super) fn attack_area_command(&mut self, id: u32, area: usize) {
        let Some(o) = self.object(id) else { return };
        let (mobile, projectile) = (
            self.is_mobile(o),
            self.templates[o.template].is_kind_of("PROJECTILE"),
        );
        self.command(
            id,
            CommandSource::Script,
            |ai, view, rng, effects, _, ctx| {
                ai.attack_area(view, id, rng, effects, ctx, area, mobile, projectile)
            },
        );
    }
    /// aiForceAttackObject(NO_MAX_SHOTS_LIMIT, CMD_FROM_SCRIPT).
    pub(super) fn force_attack_command(&mut self, id: u32, target: u32) {
        self.command(
            id,
            CommandSource::Script,
            |ai, view, rng, effects, _, ctx| {
                ai.attack_object(
                    view,
                    id,
                    rng,
                    effects,
                    ctx,
                    target,
                    true,
                    false,
                    CommandSource::Script,
                )
            },
        );
    }
    /// doNamedTransferAssetsToPlayer: setTeam to the player's default team, then
    /// updateTeamAndPlayerStuff's updateUpgradeModules.
    pub(super) fn named_transfer(&mut self, id: u32, player: u32) {
        if self
            .players
            .as_ref()
            .and_then(|r| r.player(player))
            .is_none()
        {
            return;
        }
        if self.set_object_team(id, player)
            && let Some(index) = self.index(id)
        {
            self.update_upgrade_modules(index);
        }
    }
    /// Player::setUnitsShouldHunt(TRUE, CMD_FROM_SCRIPT): every team member but
    /// dozers, harvesters and IGNORES_SELECT_ALL units hunts; the player's hunt
    /// states then keep going without victims and ignore attack priorities when
    /// those find none.
    pub(super) fn player_hunt(&mut self, player: u32) {
        self.hunting_players.insert(player);
        let Some(registry) = self.players.as_ref() else {
            return;
        };
        let ids: Vec<u32> = self
            .objects()
            .filter(|o| {
                let t = &self.templates[o.template];
                o.team.is_some_and(|t| registry.teams[t].owner == player)
                    && o.ai.is_some()
                    && !["DOZER", "HARVESTER", "IGNORES_SELECT_ALL"]
                        .iter()
                        .any(|k| t.is_kind_of(k))
            })
            .map(|o| o.actor.id)
            .collect();
        let source = CommandSource::Script;
        for id in ids {
            if !self.jet_gate(id, source, JetCommand::Hunt)
                && !self.hack_gate(id, source, JetCommand::Hunt)
            {
                self.hunt_order(id, source);
            }
        }
    }
    /// pointInTrigger for an object position.
    pub(super) fn point_in_area(&self, area: usize, p: [f32; 3]) -> bool {
        self.trigger_areas
            .as_ref()
            .and_then(|a| a.get(area))
            .is_some_and(|a| a.contains([p[0] as i32, p[1] as i32]))
    }
    /// ContainModuleInterface::getContainMax() - getContainCount().
    pub fn contain_free_slots(&self, id: u32) -> Option<usize> {
        let o = self.object(id)?;
        let data = Self::transport_data_of(o)?;
        let count = o.contain.as_ref().map_or(0, |c| c.riders.len()) as i32;
        Some((data.slots - count).max(0) as usize)
    }
    /// doTeamStop: groupIdle(CMD_FROM_SCRIPT); disbanding merges into the player's default.
    pub(super) fn team_stop(&mut self, engine: &Engine, team: &str, disband: bool) {
        let Some(instance) = self.script_team(engine, team) else {
            return;
        };
        for id in self.team_members(instance) {
            let o = self.object(id).unwrap();
            if o.ai.is_none() {
                continue;
            }
            self.build_idle(id);
            if disband {
                let player = self.object(id).unwrap().actor.player;
                let default = self
                    .players
                    .as_ref()
                    .and_then(|r| r.player(player))
                    .map(|p| p.default_team);
                let index = self.index(id).unwrap();
                if let Some(default) = default {
                    self.join_team(index, default);
                }
                self.objects[index]
                    .as_mut()
                    .unwrap()
                    .set_team_instance(None, &mut self.team_joins);
            }
        }
        if disband {
            self.remove_team_instance(instance);
        }
    }
    /// doTeamAttackArea: groupAttackArea, each member's privateAttackArea.
    pub(super) fn team_attack_area(
        &mut self,
        engine: &Engine,
        current: u32,
        team: &str,
        area: &str,
    ) {
        let Some(instance) = self.script_team(engine, team) else {
            return;
        };
        let Some(area) = self.qualified_trigger_area(current, area) else {
            return;
        };
        for id in self.team_group(instance) {
            if self.object(id).unwrap().ai.is_none()
                || self.order_held(id, CommandSource::Script, JetCommand::AttackArea(area))
            {
                continue;
            }
            self.attack_area_command(id, area);
        }
    }
    /// doTeamAvailableForRecruitment: Team::setRecruitable.
    pub(super) fn team_recruitable(&mut self, engine: &Engine, team: &str, recruitable: bool) {
        let Some(instance) = self.script_team(engine, team) else {
            return;
        };
        self.teams.as_mut().unwrap().instances[instance as usize].recruitable = Some(recruitable);
    }
    /// doTeamPartialUseCommandButton: of the members the button `isValidToUseOn`,
    /// the first (percentage / 100 * count, truncated) press it.
    pub(super) fn team_partial_use_command_button(
        &mut self,
        engine: &Engine,
        percentage: f32,
        team: &str,
        ability: &str,
    ) {
        let Some(instance) = self.script_team(engine, team) else {
            return;
        };
        let Some(button) = self.retained.command_buttons.get(ability).cloned() else {
            return;
        };
        let valid: Vec<u32> = self
            .team_members(instance)
            .into_iter()
            .filter(|&id| self.button_valid_without_target(id, &button))
            .collect();
        let count = (percentage / 100.0 * valid.len() as f32) as usize;
        for id in valid.into_iter().take(count) {
            self.do_command_button(id, &button);
        }
    }
    /// `CommandButton::isValidToUseOn(source, NULL, NULL, CMD_FROM_SCRIPT)`. An upgrade
    /// button needs a producer with no upgrade queued, affected by and without the
    /// upgrade. Any other button needs no object or position target and a special
    /// power module whose power `canDoSpecialPower` allows without a target (readiness
    /// is not checked): remote charges, CIA intelligence, communications download,
    /// dirty nuke detonation, battle plans and the Baikonur rocket.
    fn button_valid_without_target(&self, id: u32, button: &crate::command::Button) -> bool {
        if let Some(upgrade) = &button.upgrade {
            let Some(q) = self.production.as_ref().and_then(|p| p.queues.get(&id)) else {
                return false;
            };
            return !q.entries.iter().any(|e| e.upgrade.is_some())
                && self.affected_by_upgrade(id, upgrade)
                && !self.object(id).unwrap().object_upgrades.contains(upgrade);
        }
        let Some(power) = &button.special_power else {
            return false;
        };
        if button_hunt::NEED_OBJECT_TARGET
            .iter()
            .any(|o| button.has_option(o))
            || button.has_option("NEED_TARGET_POS")
            || !self
                .object(id)
                .unwrap()
                .special_powers
                .iter()
                .any(|t| &t.power == power)
        {
            return false;
        }
        matches!(
            self.power_kind(power),
            "SPECIAL_REMOTE_CHARGES"
                | "SPECIAL_CIA_INTELLIGENCE"
                | "SPECIAL_COMMUNICATIONS_DOWNLOAD"
                | "SPECIAL_DETONATE_DIRTY_NUKE"
                | "SPECIAL_CHANGE_BATTLE_PLANS"
                | "SPECIAL_LAUNCH_BAIKONUR_ROCKET"
        )
    }
    /// doTeamCaptureNearestUnownedFactionUnit: the group enters the closest (2D, from
    /// the group center) unmanned object on the map that PartitionFilterPlayerAffiliation
    /// (ALLOW_ENEMIES | ALLOW_NEUTRAL) passes: not an ally's (one's own passes).
    pub(super) fn team_capture_nearest_unmanned(&mut self, engine: &Engine, team: &str) {
        let Some(instance) = self.script_team(engine, team) else {
            return;
        };
        let owner = self.team_owner(instance);
        let group = self.team_group(instance);
        let Some(center) = self.group_center(&group) else {
            return;
        };
        let target = self
            .objects()
            .filter(|o| {
                o.unmanned
                    && (o.actor.player == owner
                        || self.player_object_relationship(owner, o)
                            != crate::players::Relationship::Allies)
                    && !self.off_map(o.position)
            })
            .map(|o| {
                let d = (o.position[0] - center[0]).powi(2) + (o.position[1] - center[1]).powi(2);
                (d, o.actor.id)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, id)| id);
        if let Some(target) = target {
            self.group_enter(&group, target);
        }
    }
    /// `Player::hasAnyObjects`: a living member that is no projectile, inert or mine.
    pub(super) fn player_has_any_objects(&self, player: u32) -> bool {
        self.objects().any(|o| {
            let t = &self.templates[o.template];
            o.actor.player == player
                && !Self::effectively_dead(o)
                && !t.is_kind_of("PROJECTILE")
                && !t.is_kind_of("INERT")
                && !t.is_kind_of("MINE")
        })
    }
    /// `Team::hasAnyObjects`: a member that is neither effectively dead nor destroyed,
    /// and no projectile, inert object or mine. Dying members still in the team do not
    /// count, so TEAM_DESTROYED holds until their bodies leave and the empty team goes.
    pub(super) fn team_has_any_objects(&self, instance: u32) -> bool {
        self.objects().any(|o| {
            let t = &self.templates[o.template];
            o.team_instance == Some(instance)
                && !Self::effectively_dead(o)
                && !self.pending_destroy.contains(&o.actor.id)
                && !t.is_kind_of("PROJECTILE")
                && !t.is_kind_of("INERT")
                && !t.is_kind_of("MINE")
        })
    }
    /// doTeamIncreasePriority / doTeamDecreasePriority: the team's prototype
    /// production priority moves by its success increase or failure decrease.
    pub(super) fn team_priority(&mut self, engine: &Engine, team: &str, success: bool) {
        let Some(instance) = self.script_team(engine, team) else {
            return;
        };
        let system = self.teams.as_mut().unwrap();
        let prototype = system.instances[instance as usize].prototype;
        let spec = &mut system.specs[prototype];
        if success {
            spec.priority += spec.priority_success;
        } else {
            spec.priority -= spec.priority_failure;
        }
    }
    /// doMergeTeamIntoTeam: the source's members join the target, and the source goes.
    /// A target without a script team falls back to TeamFactory::findTeam: the
    /// prototype's newest instance, or (not a singleton) a new inactive one, which the
    /// merge activates. Object::setTeam makes the target's controlling player each
    /// member's owner; a member changing hands is captured (Object::onCapture: power,
    /// score, shroud and upgrade modules follow the new owner).
    pub(super) fn team_merge(&mut self, engine: &mut Engine, source: &str, target: &str) {
        let Some(source) = self.script_team(engine, source) else {
            return;
        };
        let target = match self.script_team(engine, target) {
            Some(target) => target,
            None => {
                let Some(prototype) = self.players.as_ref().and_then(|r| r.team(target)) else {
                    return;
                };
                let Some(system) = self.teams.as_ref() else {
                    return;
                };
                let singleton = self.players.as_ref().unwrap().teams[prototype].singleton;
                let newest = system
                    .instances
                    .iter()
                    .enumerate()
                    .rev()
                    .find(|(_, t)| t.prototype == prototype && !t.removed)
                    .map(|(i, _)| i as u32);
                match newest {
                    Some(instance) => instance,
                    None if !singleton => self.create_inactive_team(prototype, Some(engine)),
                    None => return,
                }
            }
        };
        if source == target {
            return;
        }
        let owner = self.team_owner(target);
        for id in self.team_members(source) {
            if self.object(id).is_some_and(|o| o.actor.player != owner) {
                self.set_object_team(id, owner);
                if let Some(index) = self.index(id) {
                    self.update_upgrade_modules(index);
                }
            }
            self.assign_team_instance(id, target);
        }
        self.remove_team_instance(source);
        if let Some(t) = self.teams.as_mut() {
            t.instances[target as usize].active = true;
        }
    }
    fn remove_team_instance(&mut self, instance: u32) {
        if let Some(t) = self.teams.as_mut() {
            t.instances[instance as usize].removed = true;
        }
        // AIPlayer::aiPreTeamDestroy: a destroyed team leaves the build and ready queues.
        for ai in self.skirmish.iter_mut().flat_map(|s| s.players.iter_mut()) {
            ai.build_queue.retain(|o| o.instance != Some(instance));
            ai.ready_queue.retain(|o| o.instance != Some(instance));
        }
    }
    /// doTeamGarrisonNearestBuilding: from the first member, nearest-first (3D) on its
    /// map side, each building's free slots filled in member order. A team led by a
    /// MONEY_HACKER looks for any internet center; others for buildings
    /// canPlayerGarrison allows the team's controller.
    pub(super) fn team_garrison_nearest(&mut self, engine: &Engine, team: &str) {
        let Some(instance) = self.script_team(engine, team) else {
            return;
        };
        let members = self.team_members(instance);
        let Some(leader) = members.first().and_then(|&id| self.object(id)) else {
            return;
        };
        let (from, player) = (leader.position, self.team_owner(instance));
        let hacker = self.templates[leader.template].is_kind_of("MONEY_HACKER");
        let side = self.off_map(from);
        let mut buildings: Vec<(f32, u32, usize)> = self
            .objects()
            .filter(|o| {
                self.off_map(o.position) == side
                    && if hacker {
                        self.templates[o.template].is_kind_of("FS_INTERNET_CENTER")
                    } else {
                        self.can_player_garrison(player, o)
                    }
            })
            .filter_map(|o| {
                let d = (0..3).map(|i| (o.position[i] - from[i]).powi(2)).sum();
                let free = self.contain_free_slots(o.actor.id)?;
                Some((d, o.actor.id, free))
            })
            .collect();
        buildings.sort_by(|a, b| a.0.total_cmp(&b.0));
        let riders: Vec<u32> = members
            .into_iter()
            .filter(|&id| {
                let o = self.object(id).unwrap();
                let t = &self.templates[o.template];
                o.ai.is_some() && t.is_kind_of("INFANTRY") && !t.is_kind_of("NO_GARRISON")
            })
            .collect();
        let mut riders = riders.into_iter();
        for (_, building, free) in buildings {
            for _ in 0..free {
                let Some(id) = riders.next() else {
                    return;
                };
                self.command(
                    id,
                    CommandSource::Script,
                    |ai, view, rng, effects, _, ctx| {
                        ai.enter_object(
                            view,
                            id,
                            rng,
                            effects,
                            ctx,
                            building,
                            true,
                            CommandSource::Script,
                        )
                    },
                );
            }
        }
    }
    /// `ActionManager::canPlayerGarrison`: a living garrisonable structure that is the
    /// player's own, or empty and on a team the player is neutral to.
    fn can_player_garrison(&self, player: u32, o: &Object) -> bool {
        if Self::effectively_dead(o)
            || !self.templates[o.template].is_kind_of("STRUCTURE")
            || !self.garrisonable(o.actor.id)
        {
            return false;
        }
        if o.actor.player == player {
            return true;
        }
        self.player_object_relationship(player, o) == crate::players::Relationship::Neutral
            && o.contain.as_ref().is_none_or(|c| c.riders.is_empty())
    }
    /// doMoveTeamTowardsNearest: the object of the types inside the trigger area, on
    /// the first AI member's side of the map edge, closest (2D) to the first member
    /// (getEstimateTeamPosition). Each member in turn takes the normal locomotor set
    /// and aiMoveToObject; the walk stops at the first member without an AI.
    pub(super) fn team_move_towards_nearest(
        &mut self,
        engine: &Engine,
        current: u32,
        team: &str,
        types: &str,
        area: &str,
    ) {
        let Some(instance) = self.script_team(engine, team) else {
            return;
        };
        let Some(area) = self.qualified_trigger_area(current, area) else {
            return;
        };
        let members = self.team_members(instance);
        let Some(&first) = members.first() else {
            return;
        };
        let filter = members
            .iter()
            .copied()
            .find(|&id| self.object(id).unwrap().ai.is_some())
            .unwrap_or(*members.last().unwrap());
        let from = self.object(first).unwrap().position;
        let Some(goal) = self.nearest_in_area(engine, types, area, from, filter) else {
            return;
        };
        for id in members {
            let Some(index) = self.index(id) else {
                continue;
            };
            if self.objects[index].as_ref().unwrap().ai.is_none() {
                return;
            }
            if self.mover(index).is_some() {
                let _ = self.choose_set(index, LOCOMOTORSET_NORMAL);
            }
            self.command(
                id,
                CommandSource::Script,
                |ai, view, rng, effects, _, ctx| {
                    ai.move_to_object(view, id, rng, effects, ctx, goal, CommandSource::Script)
                },
            );
        }
    }
    /// doMove(Unit|Team)TowardsNearest's search: the object of the types (equivalent
    /// templates match, PartitionFilterThing) in the trigger area on `filter`'s side
    /// of the map edge closest (2D) to `from`.
    fn nearest_in_area(
        &self,
        engine: &Engine,
        types: &str,
        area: usize,
        from: [f32; 3],
        filter: u32,
    ) -> Option<u32> {
        let side = self.off_map(self.object(filter)?.position);
        let names = self.templates_named(&engine.types(types));
        self.objects()
            .filter(|o| names.iter().any(|&t| self.equivalent(o.template, t)))
            .filter(|o| self.point_in_area(area, o.position) && self.off_map(o.position) == side)
            .map(|o| {
                let p = o.position;
                (
                    (p[0] - from[0]).powi(2) + (p[1] - from[1]).powi(2),
                    o.actor.id,
                )
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, target)| target)
    }
    /// Player::sellEverythingUnderTheSun: its buildings.
    pub(super) fn sell_everything(&mut self, player: u32) {
        let structures: Vec<u32> = self
            .objects()
            .filter(|o| {
                o.actor.player == player && self.templates[o.template].is_kind_of("STRUCTURE")
            })
            .map(|o| o.actor.id)
            .collect();
        for id in structures {
            self.sell_object(id);
        }
    }
    /// doTeamHunt: groupHunt(CMD_FROM_SCRIPT) for every member with an AI.
    pub(super) fn team_hunt(&mut self, engine: &Engine, team: &str) {
        let Some(instance) = self.script_team(engine, team) else {
            return;
        };
        for id in self.team_group(instance) {
            if self.object(id).unwrap().ai.is_none() {
                continue;
            }
            // aiHunt through the jet's and Hacker's aiDoCommand.
            let source = CommandSource::Script;
            if !self.jet_gate(id, source, JetCommand::Hunt)
                && !self.hack_gate(id, source, JetCommand::Hunt)
            {
                self.hunt_order(id, source);
            }
        }
    }
    /// doTeamGuardInTunnelNetwork: every AI member's aiGuardTunnelNetwork.
    pub(super) fn team_guard_in_tunnel_network(&mut self, engine: &Engine, team: &str) {
        let Some(instance) = self.script_team(engine, team) else {
            return;
        };
        for id in self.team_members(instance) {
            let o = self.object(id).unwrap();
            if o.ai.is_none() {
                continue;
            }
            let t = &self.templates[o.template];
            let (mobile, projectile) = (self.is_mobile(o), t.is_kind_of("PROJECTILE"));
            let source = CommandSource::Script;
            self.command(id, source, |ai, view, rng, effects, _, ctx| {
                ai.guard_tunnel_network(view, id, rng, effects, ctx, mobile, projectile, source)
            });
        }
    }
    /// doNamedHunt: the normal locomotor set, then aiHunt(CMD_FROM_SCRIPT).
    pub(super) fn named_hunt(&mut self, unit: &str) {
        let Some(id) = self.script_unit_normal(unit) else {
            return;
        };
        let source = CommandSource::Script;
        if !self.jet_gate(id, source, JetCommand::Hunt)
            && !self.hack_gate(id, source, JetCommand::Hunt)
        {
            self.hunt_order(id, source);
        }
    }
    /// Team::killTeam: evacuateTeam empties the members' containers, then the members
    /// still on the team die (tech buildings turn neutral instead).
    pub(super) fn team_kill(&mut self, engine: &Engine, team: &str) {
        let Some(instance) = self.script_team(engine, team) else {
            return;
        };
        let full: Vec<u32> = self
            .team_members(instance)
            .into_iter()
            .filter(|&id| {
                let o = self.object(id).unwrap();
                !Self::effectively_dead(o)
                    && o.contain.as_ref().is_some_and(|c| !c.riders.is_empty())
            })
            .collect();
        for container in full {
            for rider in self.riders(container) {
                self.remove_from_contain(container, rider, false);
            }
        }
        let doomed: Vec<u32> = self
            .team_members(instance)
            .into_iter()
            .filter(|&id| !Self::effectively_dead(self.object(id).unwrap()))
            .collect();
        for id in doomed {
            if self.templates[self.object(id).unwrap().template].is_kind_of("TECH_BUILDING") {
                self.set_object_team(id, MAP_PLAYER_BASE);
            } else {
                self.kill_object(id);
            }
        }
    }
    /// doIdleAllPlayerUnits for every human player (setUnitsShouldIdleOrResume): each
    /// non-structure AI team member moves to its own position to stop.
    pub(super) fn idle_all_units(&mut self) {
        for id in self.human_units() {
            let o = self.object(id).unwrap();
            let (goal, mobile) = (o.position, self.is_mobile(o));
            if self.order_held(id, CommandSource::Script, JetCommand::MoveTo(goal)) {
                continue;
            }
            self.command(
                id,
                CommandSource::Script,
                |ai, view, rng, effects, _, ctx| {
                    ai.move_to_position(
                        view,
                        id,
                        rng,
                        effects,
                        ctx,
                        goal,
                        mobile,
                        false,
                        CommandSource::Script,
                    )
                },
            );
        }
    }
    /// setUnitsShouldIdleOrResume's objects for every human player: the
    /// non-structure team members with an AI.
    pub(super) fn human_units(&self) -> Vec<u32> {
        let Some(registry) = self.players.as_ref() else {
            return vec![];
        };
        let humans: Vec<u32> = registry
            .players
            .iter()
            .filter(|p| p.kind == crate::players::Kind::Human)
            .map(|p| p.id)
            .collect();
        let Some(teams) = self.teams.as_ref() else {
            return vec![];
        };
        self.objects()
            .filter(|o| {
                o.team_instance.is_some_and(|i| {
                    let prototype = teams.instances[i as usize].prototype;
                    humans.contains(&registry.teams[prototype].owner)
                }) && o.ai.is_some()
                    && !self.templates[o.template].is_kind_of("STRUCTURE")
            })
            .map(|o| o.actor.id)
            .collect()
    }
    /// `privateHunt` for one object.
    pub(super) fn hunt_order(&mut self, id: u32, source: CommandSource) {
        let Some(o) = self.object(id) else { return };
        let t = &self.templates[o.template];
        let (mobile, projectile) = (self.is_mobile(o), t.is_kind_of("PROJECTILE"));
        self.command(id, source, |ai, view, rng, effects, _, ctx| {
            ai.hunt(view, id, rng, effects, ctx, mobile, projectile, source)
        });
    }
    /// doTeamEnterNamed: groupEnter, every AI member's aiEnter into the named unit.
    pub(super) fn team_enter_named(&mut self, engine: &Engine, team: &str, unit: &str) {
        let Some(instance) = self.script_team(engine, team) else {
            return;
        };
        let Some(target) = self.unit_named(unit).map(|o| o.actor.id) else {
            return;
        };
        let group = self.team_group(instance);
        self.group_enter(&group, target);
    }
    /// evaluateTeamIsContained: every member (`all`) or some member is inside a
    /// container; an empty or missing team is not.
    fn team_contained(&self, engine: &Engine, team: &str, all: bool) -> bool {
        let Some(instance) = self.script_team(engine, team) else {
            return false;
        };
        let members = self.team_members(instance);
        let contained = |id: &u32| self.contained_by(*id).is_some();
        if all {
            !members.is_empty() && members.iter().all(contained)
        } else {
            members.iter().any(contained)
        }
    }
    /// doTeamGarrisonSpecificBuilding: a container takes the team's group in when it
    /// is a structure nobody entered this pass, or the team's player just entered it.
    pub(super) fn team_garrison_building(&mut self, engine: &Engine, team: &str, building: &str) {
        let Some(instance) = self.script_team(engine, team) else {
            return;
        };
        let Some(target) = self.unit_named(building).map(|o| o.actor.id) else {
            return;
        };
        let o = self.object(target).unwrap();
        if self.contain_max(target).is_none() {
            return;
        }
        let entered = self.player_who_entered(o);
        let structure = self.templates[o.template].is_kind_of("STRUCTURE");
        if !(structure && entered.is_none() || entered == Some(self.team_owner(instance))) {
            return;
        }
        let group = self.team_group(instance);
        self.group_enter(&group, target);
    }
    /// doTeamIdleForFramecount: groupIdle, then setSequentialTimer on the first
    /// sequence running on the team.
    pub(super) fn team_idle_for_frames(&mut self, engine: &mut Engine, team: &str, frames: i32) {
        let Some(instance) = self.script_team(engine, team) else {
            return;
        };
        for id in self.team_group(instance) {
            if self.object(id).is_some_and(|o| o.ai.is_some()) {
                if self.order_held(id, CommandSource::Script, JetCommand::Idle) {
                    continue;
                }
                self.command(
                    id,
                    CommandSource::Script,
                    |ai, view, rng, effects, _, ctx| {
                        ai.idle(
                            view,
                            id,
                            rng,
                            effects,
                            ctx,
                            false,
                            false,
                            CommandSource::Script,
                        )
                    },
                );
            }
        }
        if let Some(chain) = engine.sequential.iter_mut().find(|c| c[0].team == instance) {
            chain[0].frames_to_wait = frames;
        }
    }
    /// AIGroup::groupEnter: every AI member's aiEnter into `target`.
    pub(super) fn group_enter(&mut self, group: &[u32], target: u32) {
        for &id in group {
            let o = self.object(id).unwrap();
            if o.ai.is_none() {
                continue;
            }
            let mobile = self.is_mobile(o);
            self.command(
                id,
                CommandSource::Script,
                |ai, view, rng, effects, _, ctx| {
                    ai.enter_object(
                        view,
                        id,
                        rng,
                        effects,
                        ctx,
                        target,
                        mobile,
                        CommandSource::Script,
                    )
                },
            );
        }
    }
    /// doTeamExitAll: groupEvacuate, each member container's riders exit; an
    /// airborne aircraft moves to the ground (its highest layer) below it and
    /// evacuates there (aiMoveToAndEvacuate).
    pub(super) fn team_exit_all(&mut self, engine: &Engine, team: &str) {
        let Some(instance) = self.script_team(engine, team) else {
            return;
        };
        for container in self.team_group(instance) {
            let o = self.object(container).unwrap();
            if o.ai.is_some()
                && o.airborne_target
                && self.templates[o.template].is_kind_of("AIRCRAFT")
            {
                let mut pos = o.position;
                let mobile = self.is_mobile(o);
                let terrain = self.terrain.as_ref().unwrap();
                let layer = terrain.highest_layer_for_destination(pos);
                pos[2] = terrain.layer_height(pos[0], pos[1], layer);
                self.command(
                    container,
                    CommandSource::Script,
                    |ai, view, rng, effects, _, ctx| {
                        ai.move_to_and_evacuate(
                            view,
                            container,
                            rng,
                            effects,
                            ctx,
                            pos,
                            false,
                            mobile,
                            CommandSource::Script,
                        )
                    },
                );
                continue;
            }
            for rider in self.riders(container) {
                self.command(
                    rider,
                    CommandSource::Script,
                    |ai, view, rng, effects, _, ctx| {
                        ai.exit_object(
                            view,
                            rider,
                            rng,
                            effects,
                            ctx,
                            container,
                            CommandSource::Script,
                        )
                    },
                );
            }
        }
    }
    /// TerrainLogic::getWaypointByName.
    pub(super) fn waypoint_named(&self, name: &str) -> Option<usize> {
        self.waypoints.iter().position(|w| w.name == name)
    }
    /// A named waypoint's location (`findNamedWaypoint`), for the client's camera.
    pub fn named_waypoint(&self, name: &str) -> Option<[f32; 2]> {
        Some(self.waypoints[self.waypoint_named(name)?].position)
    }
    /// A named script unit's object, AI-driven, after `leaveGroup` and
    /// `chooseLocomotorSet(LOCOMOTORSET_NORMAL)` (AI groups are per command here).
    pub(super) fn script_unit_normal(&mut self, unit: &str) -> Option<u32> {
        let id = self.unit_named(unit)?.actor.id;
        let index = self.index(id)?;
        self.objects[index].as_ref().unwrap().ai.as_ref()?;
        if self.mover(index).is_some() {
            let _ = self.choose_set(index, LOCOMOTORSET_NORMAL);
        }
        Some(id)
    }
    /// One member's aiFollowWaypointPath(AsTeam)(CMD_FROM_SCRIPT).
    pub(super) fn follow_path_order(&mut self, id: u32, waypoint: usize, group: bool, exact: bool) {
        let o = self.object(id).unwrap();
        let mobile = self.is_mobile(o);
        self.command(
            id,
            CommandSource::Script,
            |ai, view, rng, effects, _, ctx| {
                ai.follow_waypoint_path(
                    view,
                    id,
                    rng,
                    effects,
                    ctx,
                    waypoint,
                    false,
                    group,
                    exact,
                    mobile,
                    CommandSource::Script,
                )
            },
        );
    }
    /// doTeamFollowWaypoints: the path's waypoint closest to the members' mean
    /// position, followed by every AI member.
    pub(super) fn team_follow_waypoints(
        &mut self,
        engine: &Engine,
        team: &str,
        path: &str,
        as_team: bool,
        exact: bool,
    ) {
        let Some(instance) = self.script_team(engine, team) else {
            return;
        };
        let members = self.team_members(instance);
        if members.is_empty() {
            return;
        }
        let mut center = [0.0f32; 3];
        for &id in &members {
            let p = self.object(id).unwrap().position;
            for k in 0..3 {
                center[k] += p[k];
            }
        }
        let n = members.len() as f32;
        let center = center.map(|v| v / n);
        let Some(waypoint) = self.closest_waypoint_on_path(center, path) else {
            return;
        };
        for id in self.team_group(instance) {
            if self.object(id).is_some_and(|o| o.ai.is_some())
                && !self.order_held(
                    id,
                    CommandSource::Script,
                    JetCommand::FollowWaypoints(waypoint, as_team, exact),
                )
            {
                self.follow_path_order(id, waypoint, as_team, exact);
            }
        }
    }
    /// doNamedFollowWaypoints(Exact): from the path's waypoint closest to the unit.
    pub(super) fn named_follow_waypoints(&mut self, unit: &str, path: &str, exact: bool) {
        let Some(position) = self.unit_named(unit).map(|o| o.position) else {
            return;
        };
        if self.unit_named(unit).is_some_and(|o| o.ai.is_none()) {
            return;
        }
        let Some(waypoint) = self.closest_waypoint_on_path(position, path) else {
            return;
        };
        if let Some(id) = self.script_unit_normal(unit)
            && !self.order_held(
                id,
                CommandSource::Script,
                JetCommand::FollowWaypoints(waypoint, false, exact),
            )
        {
            self.follow_path_order(id, waypoint, false, exact);
        }
    }
    /// doNamedMoveToWaypoint: aiMoveToPosition(CMD_FROM_SCRIPT) to the waypoint.
    pub(super) fn named_move_to(&mut self, unit: &str, waypoint: &str) {
        if self.unit_named(unit).is_none() {
            return;
        }
        let Some(w) = self.waypoint_named(waypoint) else {
            return;
        };
        let goal = self.waypoint_location(w);
        let Some(id) = self.script_unit_normal(unit) else {
            return;
        };
        let mobile = self.is_mobile(self.object(id).unwrap());
        if self.order_held(id, CommandSource::Script, JetCommand::MoveTo(goal)) {
            return;
        }
        self.command(
            id,
            CommandSource::Script,
            |ai, view, rng, effects, _, ctx| {
                ai.move_to_position(
                    view,
                    id,
                    rng,
                    effects,
                    ctx,
                    goal,
                    mobile,
                    false,
                    CommandSource::Script,
                )
            },
        );
    }
    /// doNamedAttack: aiForceAttackObject(NO_MAX_SHOTS_LIMIT, CMD_FROM_SCRIPT).
    pub(super) fn named_attack(&mut self, unit: &str, victim: &str) {
        let Some(target) = self.unit_named(victim).map(|o| o.actor.id) else {
            return;
        };
        if self.unit_named(unit).is_none() {
            return;
        }
        let Some(id) = self.script_unit_normal(unit) else {
            return;
        };
        if !self.order_held(id, CommandSource::Script, JetCommand::ForceAttack(target)) {
            self.force_attack_command(id, target);
        }
    }
    /// doTeamGuard (each AI member at its own position) and doTeamGuardPosition
    /// (groupGuardPosition at the waypoint), GUARDMODE_NORMAL from a script.
    pub(super) fn team_guard(&mut self, engine: &Engine, team: &str, at: Option<[f32; 3]>) {
        let Some(instance) = self.script_team(engine, team) else {
            return;
        };
        let members = if at.is_some() {
            self.team_group(instance)
        } else {
            self.team_members(instance)
        };
        for id in members {
            let o = self.object(id).unwrap();
            if o.ai.is_none() {
                continue;
            }
            let (position, mobile) = (at.unwrap_or(o.position), self.is_mobile(o));
            if self.order_held(
                id,
                CommandSource::Script,
                JetCommand::GuardPosition(position, 0),
            ) {
                continue;
            }
            self.command(
                id,
                CommandSource::Script,
                |ai, view, rng, effects, _, ctx| {
                    ai.guard_position(
                        view,
                        id,
                        rng,
                        effects,
                        ctx,
                        position,
                        // GUARDMODE_NORMAL.
                        0,
                        mobile,
                        false,
                        CommandSource::Script,
                    )
                },
            );
        }
    }
    /// Team::deleteTeam(FALSE): a player's default team first empties its containers
    /// (removeAllContained), then every member is destroyed.
    pub(super) fn team_delete(&mut self, engine: &Engine, team: &str, living: bool) {
        let Some(instance) = self.script_team(engine, team) else {
            return;
        };
        let members = self.team_members(instance);
        let default = self.teams.as_ref().and_then(|system| {
            let prototype = system.instances.get(instance as usize)?.prototype;
            let registry = self.players.as_ref()?;
            let owner = registry.teams.get(prototype)?.owner;
            Some(registry.player(owner)?.default_team == prototype)
        });
        if default == Some(true) {
            for &id in &members {
                for rider in self.riders(id) {
                    self.remove_from_contain(id, rider, false);
                }
            }
        }
        for id in self.team_members(instance) {
            if living && self.object(id).is_some_and(Self::effectively_dead) {
                continue;
            }
            self.queue_destroy(id);
        }
    }
    /// createUnitOnTeamAt. A missing team is made with TeamFactory::createTeam
    /// (createInactiveTeam, then setActive); the object starts at the origin and moves
    /// to the waypoint when there is one. The empty name leaves it unnamed.
    pub(super) fn create_named_on_team(
        &mut self,
        engine: &mut Engine,
        unit: &str,
        template: &str,
        team: &str,
        waypoint: &str,
    ) {
        let at = self
            .waypoint_named(waypoint)
            .map_or([0.0; 3], |w| self.waypoint_location(w));
        self.create_on_team(engine, unit, template, team, at, 0.0);
    }
    /// createUnitOnTeamAt and doCreateObject: unless a living object holds the name,
    /// a new object of the template on the team (made and activated when it has no
    /// instance) at `at`, taking the name.
    pub(super) fn create_on_team(
        &mut self,
        engine: &mut Engine,
        unit: &str,
        template: &str,
        team: &str,
        at: [f32; 3],
        angle: f32,
    ) {
        // doCreateObject looks the name up only for a named unit.
        if !unit.is_empty()
            && self
                .unit_named(unit)
                .is_some_and(|o| !Self::effectively_dead(o))
        {
            return;
        }
        let instance = match self.script_team(engine, team) {
            Some(instance) => instance,
            None => {
                let Some(prototype) = self.players.as_ref().and_then(|r| r.team(team)) else {
                    return;
                };
                if self.teams.is_none() {
                    return;
                }
                let instance = self.create_inactive_team(prototype, Some(engine));
                self.activate_instance(instance);
                instance
            }
        };
        if self.template_index(template).is_none() {
            return;
        }
        let prototype = self.teams.as_ref().unwrap().instances[instance as usize].prototype;
        let owner = self.players.as_ref().unwrap().teams[prototype].owner;
        let Some(id) = self.new_payload_object(template, owner, at, angle) else {
            return;
        };
        self.assign_team_instance(id, instance);
        if !unit.is_empty() {
            match self.named.iter_mut().find(|(n, _)| n == unit) {
                Some((_, held)) => *held = id,
                None => self.named.push((unit.to_owned(), id)),
            }
        }
    }
    /// doTransferTeamToPlayer: TeamPrototype::setControllingPlayer, so every instance's
    /// members now answer to the player; this team's members relook from their cells
    /// (Team::setControllingPlayer) and update their upgrade modules. Their power
    /// stays counted for the old player, as in the original.
    pub(super) fn transfer_team(&mut self, engine: &Engine, team: &str, player: u32) {
        let Some(instance) = self.script_team(engine, team) else {
            return;
        };
        let prototype = self.teams.as_ref().unwrap().instances[instance as usize].prototype;
        if let Some(registry) = self.players.as_mut() {
            Arc::make_mut(registry).teams[prototype].owner = player;
        }
        let system = self.teams.as_ref().unwrap();
        let all: Vec<u32> = (0..system.instances.len() as u32)
            .filter(|&i| system.instances[i as usize].prototype == prototype)
            .flat_map(|i| self.team_members(i))
            .collect();
        for id in all {
            if let Some(index) = self.index(id) {
                self.objects[index].as_mut().unwrap().actor.player = player;
            }
        }
        for id in self.team_members(instance) {
            self.handle_shroud(id);
            if let Some(index) = self.index(id) {
                self.update_upgrade_modules(index);
            }
        }
    }
    /// doCreateReinforcements without a transport: a new inactive instance whose
    /// units line up from the TeamTemplateInfo's reinforcement origin (else the
    /// destination), 2.25 major radii apart in x and a row of two radii per unit line.
    /// The team then activates and, from an origin elsewhere, group-moves to the
    /// destination.
    pub(super) fn create_reinforcements(
        &mut self,
        engine: &mut Engine,
        team: &str,
        waypoint: &str,
    ) {
        let Some(w) = self.waypoint_named(waypoint) else {
            return;
        };
        let destination = self.waypoint_location(w);
        let Some(prototype) = self.players.as_ref().and_then(|r| r.team(team)) else {
            return;
        };
        let Some(spec) = self
            .teams
            .as_ref()
            .and_then(|t| t.specs.get(prototype).cloned())
        else {
            return;
        };
        let mut origin = destination;
        let mut moves = false;
        if let Some(o) = self.waypoint_named(&spec.reinforcement_origin) {
            origin = self.waypoint_location(o);
            moves = origin[0] != destination[0] || origin[1] != destination[1];
        }
        let instance = self.create_inactive_team(prototype, Some(engine));
        let owner = self.players.as_ref().unwrap().teams[prototype].owner;
        // The transport comes first, so its paradrop capability is known.
        let mut transport = None;
        if self.template_index(&spec.transport).is_some()
            && let Some(id) = self.new_payload_object(&spec.transport, owner, origin, 0.0)
        {
            self.assign_team_instance(id, instance);
            transport = Some(id);
        }
        let delivery = transport.and_then(|t| self.script_delivery(t));
        let put_in_container = delivery
            .as_ref()
            .and_then(|d| d.put_in_container.clone())
            .filter(|name| self.template_index(name).is_some());
        for unit in &spec.units {
            let mut pos = origin;
            if self.template_index(&unit.name).is_some() {
                let mut radius = None;
                for j in 0..unit.max.max(0) {
                    let Some(id) = self.new_payload_object(&unit.name, owner, origin, 0.0) else {
                        continue;
                    };
                    self.assign_team_instance(id, instance);
                    let major = self.major_radius(id);
                    pos[0] = origin[0] + 2.25 * j as f32 * major;
                    pos[2] = self.ground_height(pos[0], pos[1]);
                    let _ = self.set_position(id, pos);
                    radius = Some(major);
                }
                if let Some(major) = radius {
                    pos[1] += 2.0 * major;
                }
            }
            origin[1] = pos[1];
        }
        let origin = destination;
        if spec.starts_full {
            self.reinforcements_start_full(instance, transport);
        }
        let Some(first) = transport else {
            self.activate_instance(instance);
            if moves {
                let group = self.team_group(instance);
                if !group.is_empty() {
                    self.group_move_to_position(&group, destination, CommandSource::Script);
                }
            }
            return;
        };
        let transport_template = self.object(first).unwrap().template;
        let mut transport = first;
        let mut count = 1;
        if self
            .object(first)
            .and_then(Self::transport_data_of)
            .is_some()
        {
            for member in self.team_members(instance) {
                let Some(o) = self.object(member) else {
                    continue;
                };
                // isEquivalentTo: another chassis of the transport is a transport too.
                if self.equivalent(o.template, transport_template)
                    || self.contained_by(member).is_some()
                {
                    continue;
                }
                let mut pos = origin;
                pos[0] += count as f32 * self.major_radius(transport);
                pos[2] = self.ground_height(pos[0], pos[1]);
                // A valid container that is full: another transport.
                if !self.valid_container_for(transport, member, false) {
                    continue;
                }
                if !self.valid_container_for(transport, member, true)
                    && let Some(id) = self.new_payload_object(&spec.transport, owner, pos, 0.0)
                {
                    self.assign_team_instance(id, instance);
                    transport = id;
                    count += 1;
                }
                let mut rider = member;
                if let Some(name) = &put_in_container
                    && let Some(chute) = self.new_payload_object(name, owner, pos, 0.0)
                {
                    self.assign_team_instance(chute, instance);
                    if self.valid_container_for(chute, member, true) {
                        self.add_to_contain(chute, member);
                        let at = self.index(chute).unwrap();
                        let rates = self.objects[at].as_ref().unwrap().para_rates;
                        self.parachutes
                            .insert(chute, super::payload::Parachute::new(member, rates));
                        rider = chute;
                    }
                }
                if self
                    .object(transport)
                    .and_then(Self::transport_data_of)
                    .is_some()
                {
                    self.add_to_contain(transport, rider);
                }
            }
        }
        // The team is not made active here: the transports do it once they unload.
        for member in self.team_members(instance) {
            let Some(o) = self.object(member) else {
                continue;
            };
            if o.ai.is_none() {
                continue;
            }
            let ours = self.equivalent(o.template, transport_template);
            let held = o.held;
            if ours && delivery.is_some() {
                // The first transport's module delivers each time: the extra
                // transports stay where they were made.
                self.deliver_via_module_data(first, destination);
                continue;
            }
            if !ours && held {
                continue;
            }
            let index = self.index(member).unwrap();
            if self.mover(index).is_some() {
                let _ = self.choose_set(index, LOCOMOTORSET_NORMAL);
            }
            let o = self.object(member).unwrap();
            let mobile = self.is_mobile(o);
            let exit = spec.transports_exit;
            self.command(
                member,
                CommandSource::Script,
                |ai, view, rng, effects, _, ctx| {
                    if ours {
                        ai.move_to_and_evacuate(
                            view,
                            member,
                            rng,
                            effects,
                            ctx,
                            destination,
                            exit,
                            mobile,
                            CommandSource::Script,
                        )
                    } else {
                        ai.move_to_position(
                            view,
                            member,
                            rng,
                            effects,
                            ctx,
                            destination,
                            mobile,
                            false,
                            CommandSource::Script,
                        )
                    }
                },
            );
        }
    }
    fn major_radius(&self, id: u32) -> f32 {
        self.partition
            .as_ref()
            .and_then(|p| p.entry(id))
            .map_or(0.0, |e| e.geometry.major)
    }
    /// doCreateReinforcements' teamStartsFull: the PartitionSolver
    /// (PREFER_FAST_SOLUTION) fits the members, largest first, into the team's other
    /// transports, largest first (a member needing no slots takes "lots").
    fn reinforcements_start_full(&mut self, instance: u32, transport: Option<u32>) {
        let (mut units, mut spaces) = (vec![], vec![]);
        for id in self.team_members(instance) {
            if Some(id) == transport {
                continue;
            }
            let o = self.object(id).unwrap();
            let t = &self.templates[o.template];
            if t.is_kind_of("TRANSPORT") {
                if let Some(data) = Self::transport_data_of(o) {
                    spaces.push((id, data.slots));
                }
            } else {
                let slots = match t.transport_slots {
                    0 => 0x7fffff,
                    n => n,
                };
                units.push((id, slots));
            }
        }
        // MSVC's std::sort is an insertion sort below 33 elements: stable.
        units.sort_by_key(|u| std::cmp::Reverse(u.1));
        spaces.sort_by_key(|s| std::cmp::Reverse(s.1));
        for (unit, slots) in units {
            let Some(space) = spaces.iter_mut().find(|s| slots <= s.1) else {
                continue;
            };
            space.1 -= slots;
            self.add_to_contain(space.0, unit);
        }
    }
    /// doNamedExitAll: aiEvacuate(FALSE, CMD_FROM_SCRIPT).
    pub(super) fn named_exit_all(&mut self, unit: &str) {
        if self.unit_named(unit).is_none() {
            return;
        }
        let Some(id) = self.script_unit_normal(unit) else {
            return;
        };
        self.command(
            id,
            CommandSource::Script,
            |ai, view, rng, effects, _, ctx| {
                ai.evacuate(view, id, rng, effects, ctx, CommandSource::Script)
            },
        );
    }
    /// doNamedFace* and doTeamFace*: the unit or each team member with an AI, on its
    /// normal locomotors, turns to the named object or the waypoint.
    pub(super) fn script_face(
        &mut self,
        engine: &Engine,
        who: &str,
        team: bool,
        at: &str,
        waypoint: bool,
    ) {
        let units = if team {
            match self.script_team(engine, who) {
                Some(instance) => self.team_members(instance),
                None => return,
            }
        } else {
            match self.unit_named(who) {
                Some(o) => vec![o.actor.id],
                None => return,
            }
        };
        let target = if waypoint {
            match self.waypoint_named(at) {
                Some(w) => Err(self.waypoint_location(w)),
                None => return,
            }
        } else {
            match self.unit_named(at) {
                Some(o) => Ok(o.actor.id),
                None => return,
            }
        };
        for id in units {
            if self.script_unit_ai_normal(id).is_none() {
                continue;
            }
            self.command(
                id,
                CommandSource::Script,
                |ai, view, rng, effects, _, ctx| {
                    ai.face(view, id, rng, effects, ctx, target, CommandSource::Script)
                },
            );
        }
    }
    /// An object with an AI, on its normal locomotors (`chooseLocomotorSet`).
    fn script_unit_ai_normal(&mut self, id: u32) -> Option<u32> {
        let index = self.index(id)?;
        self.objects[index].as_ref().unwrap().ai.as_ref()?;
        if self.mover(index).is_some() {
            let _ = self.choose_set(index, LOCOMOTORSET_NORMAL);
        }
        Some(id)
    }
    /// Player::garrisonAllUnits: each AI team member tries every structure in
    /// ITER_SORTED_NEAR_TO_FAR order from (50, 50, 50) — one entered by another player
    /// or that the member cannot enter (canEnterObject, with capacity) is skipped —
    /// and each aiEnter replaces the last, so the farthest valid building wins.
    pub(super) fn player_garrison_all(&mut self, player: u32) {
        let origin = [50.0f32, 50.0, 50.0];
        let mut buildings: Vec<(u32, f32)> = self
            .objects()
            .filter(|o| self.templates[o.template].is_kind_of("STRUCTURE"))
            .map(|o| {
                let d = (0..3).map(|k| (o.position[k] - origin[k]).powi(2)).sum();
                (o.actor.id, d)
            })
            .collect();
        buildings.sort_by(|a, b| a.1.total_cmp(&b.1));
        let members: Vec<u32> = self
            .objects()
            .filter(|o| o.actor.player == player && o.team_instance.is_some() && o.ai.is_some())
            .map(|o| o.actor.id)
            .collect();
        for id in members {
            let chosen = buildings.iter().rev().find(|&&(b, _)| {
                let o = self.object(b).unwrap();
                self.player_who_entered(o).is_none_or(|p| p == player)
                    && self.can_enter_object(id, b, true, CommandSource::Script)
            });
            if let Some(&(b, _)) = chosen {
                self.group_enter(&[id], b);
            }
        }
    }
    /// doNamedStopSpecialPowerCountdown: the unit's module of the power pauses or
    /// resumes its countdown.
    pub(super) fn named_pause_special_power(&mut self, unit: &str, power: &str, pause: bool) {
        let now = self.tick;
        let Some(index) = self.unit_named(unit).and_then(|o| self.index(o.actor.id)) else {
            return;
        };
        if !self.retained.special_powers.contains_key(power) {
            return;
        }
        let o = self.objects[index].as_ref().unwrap();
        let Some(slot) = o.special_powers.iter().position(|t| t.power == power) else {
            return;
        };
        let percent = self.percent_ready(o.actor.player, &o.special_powers[slot]);
        self.objects[index].as_mut().unwrap().special_powers[slot].pause(pause, now, percent);
    }
    /// doUnitIdleForFramecount: the unit idles and its sequential script waits.
    pub(super) fn unit_idle_for_frames(&mut self, engine: &mut Engine, unit: &str, frames: i32) {
        let Some(o) = self.unit_named(unit).filter(|o| o.ai.is_some()) else {
            return;
        };
        let id = o.actor.id;
        if !self.order_held(id, CommandSource::Script, JetCommand::Idle) {
            self.command(
                id,
                CommandSource::Script,
                |ai, view, rng, effects, _, ctx| {
                    ai.idle(
                        view,
                        id,
                        rng,
                        effects,
                        ctx,
                        false,
                        false,
                        CommandSource::Script,
                    )
                },
            );
        }
        if let Some(chain) = engine
            .sequential
            .iter_mut()
            .find(|c| c[0].object == Some(id))
        {
            chain[0].frames_to_wait = frames;
        }
    }
    /// doTeamGuardObject: every group member with an AI guards the object.
    pub(super) fn team_guard_object(&mut self, engine: &Engine, team: &str, unit: &str) {
        let Some(target) = self.unit_named(unit).map(|o| o.actor.id) else {
            return;
        };
        let Some(instance) = self.script_team(engine, team) else {
            return;
        };
        for id in self.team_group(instance) {
            let o = self.object(id).unwrap();
            if o.ai.is_none() {
                continue;
            }
            let mobile = self.is_mobile(o);
            if self.order_held(
                id,
                CommandSource::Script,
                JetCommand::GuardObject(target, 0),
            ) {
                continue;
            }
            self.command(
                id,
                CommandSource::Script,
                |ai, view, rng, effects, _, ctx| {
                    ai.guard_object(
                        view,
                        id,
                        rng,
                        effects,
                        ctx,
                        target,
                        // GUARDMODE_NORMAL.
                        0,
                        mobile,
                        false,
                        CommandSource::Script,
                    )
                },
            );
        }
    }
    /// doNamedGuard: the unit guards where it stands.
    pub(super) fn named_guard(&mut self, unit: &str) {
        if self.unit_named(unit).is_none() {
            return;
        }
        let Some(id) = self.script_unit_normal(unit) else {
            return;
        };
        let o = self.object(id).unwrap();
        let (position, mobile) = (o.position, self.is_mobile(o));
        if self.order_held(
            id,
            CommandSource::Script,
            JetCommand::GuardPosition(position, 0),
        ) {
            return;
        }
        self.command(
            id,
            CommandSource::Script,
            |ai, view, rng, effects, _, ctx| {
                ai.guard_position(
                    view,
                    id,
                    rng,
                    effects,
                    ctx,
                    position,
                    0,
                    mobile,
                    false,
                    CommandSource::Script,
                )
            },
        );
    }
    /// doUnitExitBuilding and doTeamExitAllBuildings: each unit with an AI, on its
    /// normal locomotors, exits what holds it (privateExit(NULL): its container,
    /// unless that is subdued).
    pub(super) fn exit_building(&mut self, engine: &Engine, who: &str, team: bool) {
        let units = if team {
            match self.script_team(engine, who) {
                Some(instance) => self.team_members(instance),
                None => return,
            }
        } else {
            match self.unit_named(who) {
                Some(o) => vec![o.actor.id],
                None => return,
            }
        };
        for id in units {
            if self.script_unit_ai_normal(id).is_none() {
                continue;
            }
            let Some(container) = self.contained_by(id) else {
                continue;
            };
            if self.object(container).is_none_or(|c| c.subdued) {
                continue;
            }
            self.command(
                id,
                CommandSource::Script,
                |ai, view, rng, effects, _, ctx| {
                    ai.exit_object(
                        view,
                        id,
                        rng,
                        effects,
                        ctx,
                        container,
                        CommandSource::Script,
                    )
                },
            );
        }
    }
    /// Player::ungarrisonAllUnits: every structure with an AI on the player's teams
    /// evacuates.
    pub(super) fn player_exit_all_buildings(&mut self, player: u32) {
        let structures: Vec<u32> = self
            .objects()
            .filter(|o| {
                o.actor.player == player
                    && o.team_instance.is_some()
                    && o.ai.is_some()
                    && self.templates[o.template].is_kind_of("STRUCTURE")
            })
            .map(|o| o.actor.id)
            .collect();
        for id in structures {
            self.command(
                id,
                CommandSource::Script,
                |ai, view, rng, effects, _, ctx| {
                    ai.evacuate(view, id, rng, effects, ctx, CommandSource::Script)
                },
            );
        }
    }
    /// doNamedUseCommandButtonAbilityUsingWaypointPath: each button of the unit's
    /// command set with the name, pressed along the path from its closest waypoint
    /// (`Object::doCommandButtonUsingWaypoints`: a CAN_USE_WAYPOINTS special power
    /// button only).
    pub(super) fn named_use_command_button_on_path(
        &mut self,
        unit: &str,
        ability: &str,
        path: &str,
    ) {
        let Some(o) = self.unit_named(unit) else {
            return;
        };
        let (id, position) = (o.actor.id, o.position);
        let Some(waypoint) = self.closest_waypoint_on_path(position, path) else {
            return;
        };
        let count = self
            .command_set_buttons(id)
            .iter()
            .filter(|(_, b)| b == ability)
            .count();
        let Some(button) = self.retained.command_buttons.get(ability).cloned() else {
            return;
        };
        for _ in 0..count {
            if self.object(id).is_none_or(|o| o.disabled(self.tick))
                || !button.has_option("CAN_USE_WAYPOINTS")
            {
                continue;
            }
            // Other button kinds do nothing (the original's debug warning).
            if let ("SPECIAL_POWER", Some(power)) = (button.command.as_str(), &button.special_power)
            {
                self.do_special_power_using_waypoints(id, power, waypoint);
            }
        }
    }
    /// doUnitGarrisonSpecificBuilding: a container nobody (as a structure) or the
    /// unit's own player entered takes the unit in.
    pub(super) fn named_garrison_building(&mut self, unit: &str, building: &str) {
        let Some(player) = self.unit_named(unit).map(|o| o.actor.player) else {
            return;
        };
        let Some(target) = self.unit_named(building).map(|o| o.actor.id) else {
            return;
        };
        if self.contain_max(target).is_none() {
            return;
        }
        let o = self.object(target).unwrap();
        let entered = self.player_who_entered(o);
        let structure = self.templates[o.template].is_kind_of("STRUCTURE");
        if !(structure && entered.is_none() || entered == Some(player)) {
            return;
        }
        if let Some(id) = self.script_unit_normal(unit) {
            self.group_enter(&[id], target);
        }
    }
    /// doNamedAttackArea: the unit attacks whatever enters the area.
    pub(super) fn named_attack_area(&mut self, current: u32, unit: &str, area: &str) {
        if self.unit_named(unit).is_none() {
            return;
        }
        let Some(area) = self.qualified_trigger_area(current, area) else {
            return;
        };
        let Some(id) = self.script_unit_normal(unit) else {
            return;
        };
        if !self.order_held(id, CommandSource::Script, JetCommand::AttackArea(area)) {
            self.attack_area_command(id, area);
        }
    }
    /// doNamedStop: aiIdle.
    pub(super) fn named_stop(&mut self, unit: &str) {
        let Some(o) = self.unit_named(unit).filter(|o| o.ai.is_some()) else {
            return;
        };
        let (id, projectile) = (
            o.actor.id,
            self.templates[o.template].is_kind_of("PROJECTILE"),
        );
        if self.order_held(id, CommandSource::Script, JetCommand::Idle) {
            return;
        }
        self.command(
            id,
            CommandSource::Script,
            |ai, view, rng, effects, _, ctx| {
                ai.idle(
                    view,
                    id,
                    rng,
                    effects,
                    ctx,
                    projectile,
                    false,
                    CommandSource::Script,
                )
            },
        );
    }
    /// doExitSpecificBuilding: a structure with an AI evacuates; one without empties
    /// its container.
    pub(super) fn exit_specific_building(&mut self, building: &str) {
        let Some(o) = self.unit_named(building) else {
            return;
        };
        if !self.templates[o.template].is_kind_of("STRUCTURE") {
            return;
        }
        let id = o.actor.id;
        if o.ai.is_some() {
            self.named_exit_all(building);
            return;
        }
        for rider in self.riders(id) {
            self.remove_from_contain(id, rider, false);
        }
    }
    /// doTeamWanderInPlace: each member with an AI wanders about where it stands.
    pub(super) fn team_wander_in_place(&mut self, engine: &Engine, team: &str) {
        let Some(instance) = self.script_team(engine, team) else {
            return;
        };
        for id in self.team_members(instance) {
            let Some(index) = self.index(id) else {
                continue;
            };
            let o = self.objects[index].as_ref().unwrap();
            if o.ai.is_none() {
                continue;
            }
            let mobile = self.is_mobile(o);
            if self.mover(index).is_some() {
                let _ = self.choose_set(index, mob::LOCOMOTORSET_WANDER);
            }
            self.command(
                id,
                CommandSource::Script,
                |ai, view, rng, effects, _, ctx| {
                    ai.wander_in_place(view, id, rng, effects, ctx, mobile, CommandSource::Script)
                },
            );
        }
    }
    /// doTeamSetBoobytrapped: each member gets a new booby trap of the template on
    /// its own team, stuck at a random point of its box perimeter on the ground
    /// (GeometryInfo::makeRandomOffsetOnPerimeter; other shapes use the center).
    pub(super) fn team_set_booby_trapped(&mut self, engine: &Engine, template: &str, team: &str) {
        let Some(instance) = self.script_team(engine, team) else {
            return;
        };
        if self.template_index(template).is_none() {
            return;
        }
        for id in self.team_members(instance) {
            self.booby_trap(template, id);
        }
    }
    /// One object's booby trap (doNamedSetBoobytrapped, doTeamSetBoobytrapped).
    pub(super) fn booby_trap(&mut self, template: &str, id: u32) {
        {
            let Some(o) = self.object(id) else {
                return;
            };
            let (player, position, kind) = (o.actor.player, o.position, o.template);
            let team_instance = o.team_instance;
            let Some(trap) = self.new_payload_object(template, player, [0.0; 3], 0.0) else {
                return;
            };
            if let Some(t) = team_instance {
                self.assign_team_instance(trap, t);
            }
            let Some(ti) = self.index(trap) else {
                return;
            };
            let sticky = self.sticky_data(ti).is_some();
            if !sticky {
                return;
            }
            let geometry = self.retained.geometries.get(kind).cloned();
            let (x, y) = match geometry {
                Some(g) if g.shape == crate::partition::Shape::Box => {
                    let rng = &mut self.random.logic;
                    if rng.real(0.0, 1.0) < 0.5 {
                        let x = rng.real(-g.major, g.major);
                        let y = if rng.real(0.0, 1.0) < 0.5 {
                            -g.minor
                        } else {
                            g.minor
                        };
                        (x, y)
                    } else {
                        let y = rng.real(-g.minor, g.minor);
                        let x = if rng.real(0.0, 1.0) < 0.5 {
                            -g.major
                        } else {
                            g.major
                        };
                        (x, y)
                    }
                }
                _ => (0.0, 0.0),
            };
            let angle = self.partition_angle(id);
            let (c, s) = (
                rgenerals_compat::numeric::cos(angle),
                rgenerals_compat::numeric::sin(angle),
            );
            let at = [
                position[0] + x * c - y * s,
                position[1] + x * s + y * c,
                0.0,
            ];
            self.init_sticky_bomb(trap, id, None, Some(at));
        }
    }
    /// Player::transferAssetsFromThat: every object on `from`'s teams joins `to`'s
    /// default team (beacons stay, but no offline object is one), then all of
    /// `from`'s money moves over.
    pub(super) fn transfer_assets(&mut self, from: u32, to: u32) {
        if self.players.as_ref().and_then(|r| r.player(to)).is_none() {
            return;
        }
        let ids: Vec<u32> = self
            .objects()
            .filter(|o| o.actor.player == from)
            .map(|o| o.actor.id)
            .collect();
        for id in ids {
            self.named_transfer(id, to);
        }
        if let Some(c) = self.construction.as_mut() {
            let money = c
                .report
                .players
                .get_mut(&from)
                .map_or(0, |m| std::mem::take(&mut m.money));
            if let Some(m) = c.report.players.get_mut(&to) {
                m.money = m.money.saturating_add(money);
            }
        }
    }
    /// doNamedSetStoppingDistance / doSetStoppingDistance: the current locomotor's
    /// setCloseEnoughDist when at least 0.5. The team action stops at the first
    /// member without an AI or locomotor.
    pub(super) fn set_stopping_distance(&mut self, ids: &[u32], distance: f32) {
        for &id in ids {
            let Some(index) = self.index(id) else { return };
            let has_locomotor = self.locomotors.contains_key(&id);
            let Some(motion) = self.objects[index]
                .as_mut()
                .unwrap()
                .ai
                .as_mut()
                .and_then(Ai::motion_mut)
                .filter(|_| has_locomotor)
            else {
                return;
            };
            if distance >= 0.5 {
                motion.set_close_enough_dist(distance);
            }
        }
    }
    /// doUnitGarrisonNearestBuilding: the nearest structure (an internet center for
    /// a hacker, never one otherwise) whose last entrant is nobody or the unit's
    /// player, entered with the normal locomotor set.
    pub(super) fn named_garrison_nearest(&mut self, unit: &str) {
        let Some(id) = self.unit_named(unit).map(|o| o.actor.id) else {
            return;
        };
        let o = self.object(id).unwrap();
        if o.ai.is_none() {
            return;
        }
        let (from, player) = (o.position, o.actor.player);
        let hacker = self.templates[o.template].is_kind_of("MONEY_HACKER");
        let pass = self.tick + u32::from(self.scripts.is_some());
        let building = self
            .objects()
            .filter(|b| {
                let t = &self.templates[b.template];
                t.is_kind_of("STRUCTURE")
                    && t.is_kind_of("FS_INTERNET_CENTER") == hacker
                    && b.actor.id != id
                    && Self::transport_data_of(b).is_some()
                    && b.contain
                        .as_ref()
                        .and_then(|c| c.entered)
                        .is_none_or(|(p, at)| at != pass || p == player)
            })
            .map(|b| {
                let d = (0..3)
                    .map(|i| (b.position[i] - from[i]).powi(2))
                    .sum::<f32>();
                (d, b.actor.id)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, b)| b);
        let Some(building) = building else { return };
        let Some(id) = self.script_unit_normal(unit) else {
            return;
        };
        self.command(
            id,
            CommandSource::Script,
            |ai, view, rng, effects, _, ctx| {
                ai.enter_object(
                    view,
                    id,
                    rng,
                    effects,
                    ctx,
                    building,
                    true,
                    CommandSource::Script,
                )
            },
        );
    }
    /// doMoveUnitTowardsNearest: aiMoveToObject on the closest object of the types
    /// inside the trigger area on the unit's side of the map edge, with the normal
    /// locomotor set.
    pub(super) fn unit_move_towards_nearest(
        &mut self,
        engine: &Engine,
        current: u32,
        unit: &str,
        types: &str,
        area: &str,
    ) {
        let Some(o) = self.unit_named(unit).filter(|o| o.ai.is_some()) else {
            return;
        };
        let (id, from) = (o.actor.id, o.position);
        let Some(area) = self.qualified_trigger_area(current, area) else {
            return;
        };
        let goal = self.nearest_in_area(engine, types, area, from, id);
        let Some(goal) = goal else { return };
        let Some(id) = self.script_unit_normal(unit).filter(|&u| u == id) else {
            return;
        };
        self.command(
            id,
            CommandSource::Script,
            |ai, view, rng, effects, _, ctx| {
                ai.move_to_object(view, id, rng, effects, ctx, goal, CommandSource::Script)
            },
        );
    }
    /// evaluateUnitHasEmptied: the first check records the riders; later checks are
    /// true when the previous frame's check saw riders and none remain. A true
    /// answer keeps the record, so every check that frame agrees.
    pub(super) fn unit_emptied(&mut self, unit: &str) -> bool {
        let Some(id) = self.unit_named(unit).map(|o| o.actor.id) else {
            return false;
        };
        let riders = self
            .object(id)
            .unwrap()
            .contain
            .as_ref()
            .map_or(0, |c| c.riders.len());
        let now = self.tick;
        let Some(status) = self.transport_statuses.iter_mut().find(|s| s.0 == id) else {
            self.transport_statuses.insert(0, (id, now, riders));
            return false;
        };
        if status.1.wrapping_add(1) == now && status.2 > 0 && riders == 0 {
            return true;
        }
        (status.1, status.2) = (now, riders);
        false
    }
    /// doAffectPlayerSkillset (AIPlayer::selectSkillset): the AI player spends its
    /// points on the one-based skill set; out of range means the first.
    pub(super) fn player_select_skillset(&mut self, player: u32, skillset: i32) {
        if let Some((choice, _)) = self.ai_skills.get_mut(&player) {
            *choice = Some(
                usize::try_from(skillset - 1)
                    .ok()
                    .filter(|&c| c < 5)
                    .unwrap_or(0),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::players::{Kind, Player, Registry, Team};
    use crate::scripts::{Action, Condition, Difficulty, List, Script};
    use crate::triggers::{TriggerArea, Waypoint};

    const THIS_TEAM: &str = "<This Team>";
    fn script(name: &str, conditions: Vec<Condition>, actions: Vec<Action>) -> Script {
        Script {
            name: name.into(),
            active: true,
            one_shot: false,
            easy: true,
            normal: true,
            hard: true,
            subroutine: false,
            delay_seconds: 0,
            conditions: vec![conditions],
            actions,
            false_actions: vec![],
            frame_to_evaluate: 0,
        }
    }
    fn add(value: i32) -> Action {
        Action::AddCounter {
            counter: "c".into(),
            value,
        }
    }
    fn inside(surfaces: i32) -> Condition {
        Condition::TeamArea {
            team: THIS_TEAM.into(),
            area: "zone".into(),
            surfaces,
            test: TeamAreaTest::InsidePartially,
        }
    }
    /// Player 2 owns the singleton team "attackers" (prototype 2): AI unit 1 without a
    /// locomotor at the zone, and rock 3 (no AI, so a ground unit) outside it.
    fn world(scripts: Vec<Script>, hooks: &[&str]) -> World {
        let player = |id, name: &str, default_team| Player {
            id,
            name: name.into(),
            key: name.into(),
            display_name: None,
            faction: String::new(),
            side: String::new(),
            base_side: String::new(),
            beacon: None,
            playable: true,
            kind: Kind::Computer,
            skirmish: false,
            difficulty: Default::default(),
            start_index: Some(0),
            default_team,
        };
        let team = |name: &str, owner| Team {
            name: name.into(),
            owner,
            singleton: true,
            attitude: 0,
        };
        let setup = |id, unit: &str, at: f32| Setup {
            id: Some(id),
            player: 2,
            unit: unit.into(),
            position: [at, at, 0.0],
            angle: 0.0,
            aim_inputs: AimInputs {
                relative_angle: 0.0,
                aim_delta: 0.0,
                preventing_aim: false,
            },
            module_tags: None,
            // Placed on the singleton, which placement activates.
            team: Some("attackers".into()),
        };
        let s = Scenario {
            schema_version: 2,
            rules: RULES.into(),
            seed: 7,
            tick_limit: 10,
            objects: vec![setup(1, "Unit", 5.5), setup(3, "Rock", 50.5)],
            players: Some(Registry {
                relationships: Default::default(),
                local: None,
                challenge: false,
                single_player: false,
                max_beacons: 0,
                players: vec![player(1000, "", 0), player(2, "ai", 1)],
                teams: vec![
                    team("team", 1000),
                    team("teamai", 2),
                    team("attackers", 2),
                    team("reserve", 2),
                ],
            }),
            ..Default::default()
        };
        let ai = ModuleSpec {
            data: ModuleData::AiUpdate {
                tag: "ai".into(),
                dozer_bored_frames: None,
                dozer: None,
                forbid_player_commands: false,
                locomotor_sleep: crate::scheduler::SLEEP_FOREVER,
                force_idle_frames: 1,
                mood: None,
                turrets: vec![],
                jet: None,
                chinook: None,
                hack: None,
                deploy: None,
                assault: None,
                wander: false,
                deliver: false,
                script_delivery: None,
                railed: None,
                flight_deck: false,
                transport: false,
            },
            interfaces: MODULEINTERFACE_UPDATE,
            phase: Phase::Initial,
            construct: vec![],
            created: vec![],
            helper: false,
        };
        let templates = vec![
            ThingTemplate {
                name: "Unit".into(),
                kind_of: vec!["VEHICLE".into()],
                vision_range: 100.0,
                modules: vec![ai],
                ..Default::default()
            },
            ThingTemplate {
                name: "Rock".into(),
                ..Default::default()
            },
            ThingTemplate {
                name: "Trap".into(),
                kind_of: vec!["BOOBY_TRAP".into()],
                modules: vec![ModuleSpec {
                    data: ModuleData::StickyBomb {
                        tag: "sticky".into(),
                        data: super::ability::StickyData {
                            offset_z: 10.0,
                            weapon: None,
                            fx: None,
                        },
                    },
                    interfaces: MODULEINTERFACE_UPDATE,
                    phase: Phase::Initial,
                    construct: vec![],
                    created: vec![],
                    helper: false,
                }],
                ..Default::default()
            },
        ];
        let mut w = World::new(&s, templates.into()).unwrap();
        let area = TriggerArea {
            name: "zone".into(),
            points: vec![[0, 0, 0], [10, 0, 0], [10, 10, 0], [0, 10, 0]],
        };
        w.enable_trigger_areas(vec![area]).unwrap();
        let spec = |prototype| crate::teams::Spec {
            prototype,
            ..Default::default()
        };
        let mut attackers = spec(2);
        attackers.generic_hooks = hooks.iter().map(|h| h.to_string()).collect();
        let rules = crate::teams::Rules {
            seconds: 10.0,
            poor_rate: 1.0,
            wealthy_rate: 1.0,
            resources_to_build: 1.0,
            max_recruit_distance: 10.0,
            attack_priority_distance: 100.0,
        };
        w.enable_team_production(vec![spec(0), spec(1), attackers, spec(3)], rules)
            .unwrap();
        w.enable_scripts(vec![List {
            player: 2,
            difficulty: Difficulty::Normal,
            scripts,
            groups: vec![],
        }])
        .unwrap();
        w
    }
    fn counter(w: &World) -> i32 {
        let e = w.script_engine().unwrap();
        e.counters
            .iter()
            .find(|c| c.name == "c")
            .map_or(0, |c| c.value)
    }
    fn set_state(w: &mut World, moving: bool) {
        w.command(
            1,
            CommandSource::Player,
            |ai, view, rng, effects, _, ctx| {
                if moving {
                    let to = [90.0, 90.0, 0.0];
                    ai.move_to_position(
                        view,
                        1,
                        rng,
                        effects,
                        ctx,
                        to,
                        true,
                        false,
                        CommandSource::Player,
                    )
                } else {
                    ai.idle(
                        view,
                        1,
                        rng,
                        effects,
                        ctx,
                        false,
                        false,
                        CommandSource::Player,
                    )
                }
            },
        );
    }

    #[test]
    fn team_has_units_distinguishes_calling_team_and_prototype_instances() {
        let mut w = world(vec![], &[]);
        Arc::make_mut(&mut w.templates)[1].kind_of = vec!["STRUCTURE".into()];
        let mut engine = w.script_engine().unwrap().clone();
        assert!(w.team_has_units(&engine, "attackers"));
        assert!(!w.team_has_units(&engine, THIS_TEAM));
        assert!(!w.team_has_units(&engine, "missing"));
        // The newest instance is empty; the older instance still has a unit.
        let system = w.teams.as_mut().unwrap();
        let empty = system.instances.len() as u32;
        system.instances.push(system.instances[2].clone());
        assert!(w.team_has_units(&engine, "attackers"));
        engine.calling_team = Some(empty);
        assert!(!w.team_has_units(&engine, "attackers"));
        assert!(!w.team_has_units(&engine, THIS_TEAM));
        engine.calling_team = Some(2);
        assert!(w.team_has_units(&engine, THIS_TEAM));
        engine.calling_team = None;
        for kind in ["PROJECTILE", "MINE", "STRUCTURE"] {
            Arc::make_mut(&mut w.templates)[0].kind_of = vec![kind.into()];
            assert!(
                !w.team_has_units(&engine, "attackers"),
                "{kind} is not a unit"
            );
        }
        Arc::make_mut(&mut w.templates)[0].kind_of = vec!["VEHICLE".into()];
        w.pending_destroy.push(1);
        assert!(!w.team_has_units(&engine, "attackers"));
        w.pending_destroy.clear();
        let o = w.objects[w.lookup[1].unwrap() as usize].as_mut().unwrap();
        o.has_body = true;
        o.actor.health = 0.0;
        assert!(!w.team_has_units(&engine, "attackers"));
    }

    #[test]
    fn lost_object_type_fires_once_per_drop_in_the_living_count() {
        let lost = Condition::PlayerLostObjectType {
            player: "<This Player>".into(),
            types: "Rock".into(),
        };
        let mut w = world(vec![script("lost", vec![lost], vec![add(1)])], &[]);
        // The first evaluation records the count (1); it is not lower than 0.
        w.step(|_| {});
        assert_eq!(counter(&w), 0);
        w.destroy(3).unwrap();
        w.step(|_| {});
        assert_eq!(counter(&w), 1);
        // The cached count is now 0, so the loss is reported only once.
        w.step(|_| {});
        assert_eq!(counter(&w), 1);
    }

    /// Source-derived Object::doCommandButton(AtObject/AtPosition) from a script: STOP
    /// idles the member, ATTACK_MOVE at a position attack-moves, and the kinds the
    /// original leaves unimplemented do nothing.
    #[test]
    fn script_command_buttons_stop_and_ignore_unimplemented_kinds() {
        let mut w = world(vec![], &[]);
        let button = |command: &str| crate::command::Button {
            name: "b".into(),
            command: command.into(),
            upgrade: None,
            object: None,
            special_power: None,
            options: vec![],
            sciences: vec![],
            weapon_slot: 0,
            max_shots: 1,
        };
        set_state(&mut w, true);
        let state = |w: &World| w.object(1).unwrap().ai.as_ref().unwrap().state();
        assert_ne!(state(&w), Some(crate::ai::AI_IDLE));
        w.do_command_button(1, &button("STOP"));
        assert_eq!(state(&w), Some(crate::ai::AI_IDLE));
        set_state(&mut w, true);
        w.do_command_button_at_object(1, &button("STOP"), 3);
        assert_eq!(state(&w), Some(crate::ai::AI_IDLE));
        set_state(&mut w, true);
        let at = w.object(1).unwrap().position;
        w.do_command_button_at_position(1, &button("STOP"), at);
        assert_eq!(state(&w), Some(crate::ai::AI_IDLE));
        // doCommandButtonAtPosition: an attack-move button attack-moves to the spot;
        // a weapon button needs NEED_TARGET_POS to attack a position.
        w.do_command_button_at_position(1, &button("FIRE_WEAPON"), at);
        assert_eq!(state(&w), Some(crate::ai::AI_IDLE));
        w.do_command_button_at_position(1, &button("ATTACK_MOVE"), at);
        assert_eq!(state(&w), Some(crate::ai::AI_ATTACK_MOVE_TO));
        let notes = w.boundaries().len();
        w.do_command_button(1, &button("EXECUTE_RAILED_TRANSPORT"));
        w.do_command_button_at_object(1, &button("EVACUATE"), 3);
        w.do_command_button_at_position(1, &button("SELL"), at);
        assert_eq!(w.boundaries().len(), notes);
    }

    /// Source-derived Team::updateState's enemy-sighted and all-clear scripts (run
    /// when a living member's sight of an enemy changes) and
    /// Team::notifyTeamOfObjectDeath's unit-destroyed script (at once outside the
    /// script engine's own run, otherwise after it).
    #[test]
    fn team_sighting_and_unit_death_hooks_run_their_scripts() {
        let sub = |name: &str, value| {
            let mut s = script(name, vec![Condition::True], vec![add(value)]);
            s.subroutine = true;
            s
        };
        let mut w = world(
            vec![sub("seen", 1), sub("clear", 10), sub("died", 100)],
            &[],
        );
        let spec = &mut w.teams.as_mut().unwrap().specs[2];
        spec.on_enemy_sighted = "seen".into();
        spec.on_all_clear = "clear".into();
        spec.on_unit_destroyed = "died".into();
        // Teammates are no enemies: nothing changes.
        w.step(|_| {});
        assert_eq!(counter(&w), 0);
        // Seeing itself as the enemy, unit 1 sees the rock 63 away in its 100 range.
        w.teams.as_mut().unwrap().instances[2]
            .relations
            .insert(2, crate::players::Relationship::Enemies);
        w.step(|_| {});
        w.step(|_| {});
        assert_eq!(counter(&w), 1, "sighted once");
        w.set_position(3, [150.5, 150.5, 0.0]).unwrap();
        w.step(|_| {});
        assert_eq!(counter(&w), 11, "then all clear");
        w.team_unit_died(2);
        assert_eq!(counter(&w), 111, "a death outside the scripts runs at once");
        let engine = w.scripts.take();
        w.team_unit_died(2);
        w.scripts = engine;
        assert_eq!(counter(&w), 111);
        w.step(|_| {});
        assert_eq!(counter(&w), 211, "and during them after them");
    }

    /// Source-derived doCreateReinforcements with a teamTransport: the transport is
    /// made first, the members board it, a full one gets another at the destination
    /// (offset by the transport count times its radius), and the team stays inactive
    /// for the transports to activate. With a DeliverPayloadAIUpdate only the first
    /// transport delivers (its module is the one called for each).
    #[test]
    fn reinforcements_board_transports_and_wait_for_them() {
        let mut w = world(vec![], &[]);
        let mut templates = w.templates.to_vec();
        templates[0].transport_slots = 1;
        let ModuleData::AiUpdate { .. } = templates[0].modules[0].data else {
            unreachable!()
        };
        let mut ai = templates[0].modules[0].clone();
        let transport: super::super::contain::TransportData =
            serde_json::from_value(serde_json::json!({
                "slots": 2, "health_regen": 0.0, "damage_percent": 0.0,
                "allow_inside": ["VEHICLE"], "forbid_inside": [], "allow_allies": true,
                "allow_enemies": false, "allow_neutral": false, "exit_delay": 0,
                "exit_paths": 0, "go_aggressive": false, "reset_mood": false,
                "mux": {"death_types": [], "veterancy_levels": [],
                        "exempt_status": [], "required_status": []}
            }))
            .unwrap();
        let contain = ModuleSpec {
            data: ModuleData::Transport {
                tag: "contain".into(),
                data: std::sync::Arc::new(transport),
            },
            interfaces: MODULEINTERFACE_UPDATE,
            phase: Phase::Initial,
            construct: vec![],
            created: vec![],
            helper: false,
        };
        templates.push(ThingTemplate {
            name: "Truck".into(),
            kind_of: vec!["VEHICLE".into(), "TRANSPORT".into()],
            modules: vec![ai.clone(), contain.clone()],
            ..Default::default()
        });
        if let ModuleData::AiUpdate {
            script_delivery, ..
        } = &mut ai.data
        {
            *script_delivery = Some(Box::default());
        }
        templates.push(ThingTemplate {
            name: "Plane".into(),
            kind_of: vec!["VEHICLE".into(), "TRANSPORT".into()],
            modules: vec![ai, contain],
            ..Default::default()
        });
        w.templates = templates.into();
        let terrain = Arc::new(
            crate::terrain::Terrain::new(16, 16, 0, vec![0; 256], vec![0; 32], vec![[15, 15]], 0)
                .unwrap(),
        );
        w.terrain = Some(terrain.clone());
        let water = crate::pathfinding::Water::new(vec![]).unwrap();
        let grid = crate::pathfinding::GroundGrid::new(terrain, water).unwrap();
        w.pathfinder = Some(crate::route::Pathfinder::new(&grid).unwrap());
        w.retained.move_specs = vec![None; 5].into();
        let geometry = |major| crate::partition::Geometry {
            shape: crate::partition::Shape::Sphere,
            small: true,
            major,
            minor: major,
        };
        w.enable_partition(
            40.0,
            &[
                geometry(1.0),
                geometry(1.0),
                geometry(1.0),
                geometry(3.0),
                geometry(3.0),
            ],
        )
        .unwrap();
        let waypoint = |name: &str, position| Waypoint {
            position,
            name: name.into(),
            labels: Default::default(),
            links: vec![],
        };
        w.enable_waypoints(vec![
            waypoint("start", [5.5, 40.0]),
            waypoint("drop", [40.0, 40.0]),
        ]);
        let mut engine = w.scripts.take().unwrap();
        let mut reinforce = |w: &mut World, transport: &str| {
            let spec = &mut w.teams.as_mut().unwrap().specs[3];
            spec.units = vec![crate::teams::Unit {
                name: "Unit".into(),
                min: 3,
                max: 3,
            }];
            spec.transport = transport.into();
            spec.reinforcement_origin = "start".into();
            w.create_reinforcements(&mut engine, "reserve", "drop");
            let instance = w.teams.as_ref().unwrap().instances.len() as u32 - 1;
            assert!(!w.teams.as_ref().unwrap().instances[instance as usize].active);
            let members = w.team_members(instance);
            let transports: Vec<u32> = members
                .iter()
                .copied()
                .filter(|&m| w.templates[w.object(m).unwrap().template].name == transport)
                .collect();
            // The singleton team keeps the earlier call's members.
            let units: Vec<u32> = members
                .iter()
                .copied()
                .filter(|&m| w.contained_by(m).is_some_and(|c| transports.contains(&c)))
                .collect();
            assert_eq!((transports.len(), units.len()), (2, 3));
            let mut loads: Vec<usize> = transports.iter().map(|&t| w.riders(t).len()).collect();
            loads.sort();
            assert_eq!(loads, [1, 2]);
            transports
        };
        let trucks = reinforce(&mut w, "Truck");
        let second = trucks
            .iter()
            .map(|&t| w.object(t).unwrap().position)
            .find(|p| p[0] != 5.5)
            .unwrap();
        assert_eq!([second[0], second[1]], [43.0, 40.0]);
        assert!(trucks.iter().all(|t| !w.flights.contains_key(t)));
        let planes = reinforce(&mut w, "Plane");
        let flying: Vec<_> = planes
            .iter()
            .filter(|t| w.flights.contains_key(t))
            .collect();
        assert_eq!(
            flying.len(),
            1,
            "only the first transport's module delivers"
        );
    }

    #[test]
    fn hooks_start_a_looping_sequence_that_waits_for_an_idle_team() {
        let mut launch = script(
            "launch",
            vec![inside(1)],
            vec![Action::TeamSequentialScript {
                team: THIS_TEAM.into(),
                script: "seq".into(),
                loops: 1,
            }],
        );
        launch.one_shot = true;
        let mut seq = script("seq", vec![], vec![add(1), add(10)]);
        seq.subroutine = true;
        let mut w = world(vec![launch, seq], &["", "missing", "launch"]);
        // The AI unit has no locomotor surfaces and the rock is outside: not inside.
        w.step(|_| {});
        assert!(w.script_engine().unwrap().fired.is_empty());
        let team = &w.teams.as_ref().unwrap().instances[2];
        assert_eq!(team.generic[..4], [false, false, true, true]);
        w.set_position(3, [5.5, 5.5, 0.0]).unwrap();
        w.step(|_| {});
        let e = w.script_engine().unwrap();
        assert_eq!(e.fired, [(1, 2, "launch".to_string())]);
        assert_eq!(e.sequential.len(), 1);
        assert!(!w.teams.as_ref().unwrap().instances[2].generic[2]);
        // A busy member holds the step; once idle, both passes run in one frame.
        set_state(&mut w, true);
        w.step(|_| {});
        w.step(|_| {});
        assert_eq!(counter(&w), 0);
        set_state(&mut w, false);
        w.step(|_| {});
        assert_eq!(counter(&w), 22);
        let e = w.script_engine().unwrap();
        assert!(e.sequential.is_empty());
        assert_eq!(e.condition_team, Some(2));
        // The one-shot hook never fires again.
        w.step(|_| {});
        assert_eq!(w.script_engine().unwrap().fired.len(), 1);
    }

    #[test]
    fn team_area_conditions_filter_surfaces_and_sequences_follow_their_team() {
        let mut w = world(vec![script("seq", vec![], vec![add(1)])], &[]);
        let mut engine = w.scripts.take().unwrap();
        engine.calling_team = Some(2);
        assert!(!w.team_area(
            &engine,
            2,
            THIS_TEAM,
            "zone",
            3,
            TeamAreaTest::InsidePartially
        ));
        w.set_position(3, [5.5, 5.5, 0.0]).unwrap();
        assert!(w.team_area(
            &engine,
            2,
            THIS_TEAM,
            "zone",
            1,
            TeamAreaTest::InsidePartially
        ));
        assert!(!w.team_area(
            &engine,
            2,
            THIS_TEAM,
            "zone",
            2,
            TeamAreaTest::InsidePartially
        ));
        assert!(!w.team_area(
            &engine,
            2,
            THIS_TEAM,
            "missing",
            3,
            TeamAreaTest::InsidePartially
        ));
        assert!(!w.team_area(
            &engine,
            2,
            "nobody",
            "zone",
            3,
            TeamAreaTest::InsidePartially
        ));
        // A second sequence on the team waits behind the first; destruction drops both.
        w.team_start_sequential(&mut engine, THIS_TEAM, "seq", 0);
        w.team_start_sequential(&mut engine, "attackers", "seq", 0);
        w.team_start_sequential(&mut engine, THIS_TEAM, "missing", 0);
        assert_eq!(engine.sequential.len(), 1);
        assert_eq!(engine.sequential[0].len(), 2);
        w.team_scripts_destroyed(&mut engine, 2);
        assert!(engine.sequential.is_empty() && engine.calling_team.is_none());
        // A team whose members are all dead stops after its first step.
        engine.condition_team = Some(2);
        w.team_start_sequential(&mut engine, THIS_TEAM, "seq", -1);
        w.destroy(1).unwrap();
        w.destroy(3).unwrap();
        w.update_sequential_scripts(&mut engine);
        assert!(engine.sequential.is_empty());
        assert_eq!(engine.counter("c").value, 1);
    }

    /// Source-derived Team.cpp area tests over the considered members (rock 3 only,
    /// for ground): allInside, didPartialEnter/didAllEnter while the entry is this
    /// frame or the last, then didPartialExit/didAllExit once the exit registers.
    #[test]
    fn team_area_tests_follow_entries_and_exits() {
        let mut w = world(vec![], &[]);
        let mut engine = w.scripts.take().unwrap();
        engine.calling_team = Some(2);
        let tests = |w: &World, engine: &Engine| {
            use TeamAreaTest::*;
            [
                InsidePartially,
                InsideEntirely,
                OutsideEntirely,
                EnteredPartially,
                EnteredEntirely,
                ExitedPartially,
                ExitedEntirely,
            ]
            .map(|t| w.team_area(engine, 2, THIS_TEAM, "zone", 1, t))
        };
        assert_eq!(
            tests(&w, &engine),
            [false, false, true, false, false, false, false]
        );
        w.set_position(3, [5.5, 5.5, 0.0]).unwrap();
        assert_eq!(
            tests(&w, &engine),
            [true, true, false, true, true, false, false]
        );
        // setTriggerAreaFlagsForChangeInPosition tests the previous position for
        // exits, so leaving shows on the move after.
        w.set_position(3, [50.5, 50.5, 0.0]).unwrap();
        assert_eq!(
            tests(&w, &engine),
            [true, true, false, true, true, false, false]
        );
        // Within the same frame the entry flags stay set beside the exit.
        w.set_position(3, [60.5, 60.5, 0.0]).unwrap();
        assert_eq!(
            tests(&w, &engine),
            [false, false, true, true, true, true, true]
        );
        // A missing area: nothing is inside, so the team is entirely outside.
        let missing = w.team_area(
            &engine,
            2,
            THIS_TEAM,
            "missing",
            1,
            TeamAreaTest::OutsideEntirely,
        );
        assert!(missing);
    }

    /// Source-derived ScriptConditions ownership, kind-in-area and named-area tests,
    /// and executeScript running a script once per condition-team instance (a one-shot
    /// still runs for the remaining instances).
    #[test]
    fn named_and_kind_conditions_and_condition_team_instances() {
        let add_to = |counter: &str| Action::AddCounter {
            counter: counter.into(),
            value: 1,
        };
        let mut each = script(
            "each",
            vec![Condition::TeamOwnedBy {
                team: "attackers".into(),
                player: "ai".into(),
            }],
            vec![add_to("each")],
        );
        each.one_shot = true;
        let mut w = world(
            vec![
                script(
                    "owned",
                    vec![Condition::NamedOwnedBy {
                        unit: "rock".into(),
                        player: "<This Player>".into(),
                    }],
                    vec![add_to("owned")],
                ),
                script(
                    "kind",
                    vec![Condition::UnitKindInArea {
                        player: "ai".into(),
                        comparison: crate::scripts::Comparison::Equal,
                        count: 1,
                        kind: "VEHICLE".into(),
                        area: "zone".into(),
                    }],
                    vec![add_to("kind")],
                ),
                script(
                    "inside",
                    vec![Condition::NamedArea {
                        unit: "rock".into(),
                        area: "zone".into(),
                        test: crate::scripts::NamedAreaTest::Inside,
                    }],
                    vec![add_to("inside")],
                ),
                script(
                    "outside",
                    vec![Condition::NamedArea {
                        unit: "nobody".into(),
                        area: "zone".into(),
                        test: crate::scripts::NamedAreaTest::Outside,
                    }],
                    vec![add_to("outside")],
                ),
                each,
            ],
            &[],
        );
        w.name_object(3, "rock");
        // A second instance of "attackers", made a multi-instance team.
        Arc::make_mut(w.players.as_mut().unwrap()).teams[2].singleton = false;
        let system = w.teams.as_mut().unwrap();
        system.specs[2].max_instances = 2;
        system.instances.push(system.instances[2].clone());
        w.step(|_| {});
        let e = w.script_engine().unwrap();
        let value = |name: &str| {
            e.counters
                .iter()
                .find(|c| c.name == name)
                .map_or(0, |c| c.value)
        };
        assert_eq!(
            ["owned", "kind", "inside", "outside", "each"].map(value),
            [1, 1, 0, 1, 2]
        );
        assert!(!e.lists[0].scripts[4].active);
    }

    /// Source-derived evaluateAndProgressAllSequentialScripts with m_framesToWait:
    /// TEAM_GUARD_FOR_FRAMECOUNT (doTeamIdleForFramecount, setSequentialTimer) counts
    /// down once in its own frame, and the next step runs when the count reaches
    /// zero; TEAM_WAIT_FOR_NOT_CONTAINED_PARTIAL holds while a member is contained.
    #[test]
    fn sequences_wait_frames_and_for_members_to_leave_containers() {
        let steps = vec![
            Action::TeamIdleForFrames {
                team: THIS_TEAM.into(),
                frames: 3,
            },
            add(1),
            Action::WaitForNotContained {
                team: THIS_TEAM.into(),
                all: false,
            },
            add(1),
        ];
        let mut w = world(vec![script("seq", vec![], steps)], &[]);
        let mut engine = w.scripts.take().unwrap();
        w.team_start_sequential(&mut engine, "attackers", "seq", 0);
        let mut counts = vec![];
        for _ in 0..4 {
            w.update_sequential_scripts(&mut engine);
            counts.push(engine.counter("c").value);
        }
        // Nobody is contained, so the wait passes and the idle team runs the
        // remaining steps in the same frame.
        assert_eq!(counts, [0, 0, 0, 2]);
        assert!(!w.team_contained(&engine, "attackers", false));
        assert!(!w.team_contained(&engine, "missing", true));
    }

    /// Source-derived Team::getRelationship / Player::getRelationship override order
    /// (team-to-team, team-to-player, player-to-team, players), the attacked-by
    /// conditions over the last damage source and doTransferTeamToPlayer moving the
    /// prototype and its members to the new player.
    #[test]
    fn overrides_attackers_and_team_transfer() {
        use crate::players::Relationship;
        let attacked = |c| script("hit", vec![c], vec![add(1)]);
        let mut w = world(
            vec![attacked(Condition::TeamAttackedBy {
                team: "attackers".into(),
                player: "ai".into(),
            })],
            &[],
        );
        let mut engine = w.scripts.take().unwrap();
        // Rock 3 joins the player's default team "teamai" (instance 1).
        let rock = w.index(3).unwrap();
        w.objects[rock].as_mut().unwrap().team_instance = Some(1);
        let relation = |w: &World| w.team_relationship(w.object(1).unwrap(), w.object(3).unwrap());
        assert_eq!(relation(&w), Relationship::Allies);
        let player_view = |relation| Action::PlayerTeamRelation {
            player: "ai".into(),
            team: "teamai".into(),
            relation,
        };
        let team_view = |relation| Action::TeamPlayerRelation {
            team: "attackers".into(),
            player: "ai".into(),
            relation,
        };
        w.execute_actions(&mut engine, 2, &[player_view(Some(Relationship::Enemies))]);
        assert_eq!(relation(&w), Relationship::Enemies);
        w.execute_actions(&mut engine, 2, &[team_view(Some(Relationship::Neutral))]);
        assert_eq!(relation(&w), Relationship::Neutral);
        w.execute_actions(&mut engine, 2, &[team_view(None), player_view(None)]);
        assert_eq!(relation(&w), Relationship::Allies);
        // Unit 1 damaged by the rock: the team was attacked by the rock's player.
        w.objects[rock].as_mut().unwrap().team_instance = Some(2);
        let unit = w.index(1).unwrap();
        let o = w.objects[unit].as_mut().unwrap();
        o.has_body = true;
        o.last_damage_source = Some(3);
        w.scripts = Some(engine);
        w.step(|_| {});
        assert_eq!(counter(&w), 1);
        let mut engine = w.scripts.take().unwrap();
        let transfer = Action::TransferTeam {
            team: "attackers".into(),
            player: "".into(),
        };
        w.execute_actions(&mut engine, 2, &[transfer]);
        assert_eq!(w.players.as_ref().unwrap().teams[2].owner, 1000);
        assert_eq!(w.object(1).unwrap().actor.player, 1000);
        assert_eq!(w.object(3).unwrap().actor.player, 1000);
    }

    /// Source-derived evaluateTeamAttackedByType / evaluateNamedAttackedByType over
    /// the recorded source template, evaluateTeamCreated until the team's onCreate
    /// update, evaluateIsBuildingEmpty and the reached-end conditions without a
    /// container or completed path, the named spawn refusing a living duplicate and
    /// Team::killTeam.
    #[test]
    fn attacker_types_team_creation_named_spawn_and_team_kill() {
        let bit = |name: &str, c, value| script(name, vec![c], vec![add(value)]);
        let mut w = world(
            vec![
                bit(
                    "type",
                    Condition::TeamAttackedByType {
                        team: "attackers".into(),
                        types: "Rock".into(),
                    },
                    1,
                ),
                bit(
                    "named-type",
                    Condition::NamedAttackedByType {
                        unit: "hero".into(),
                        types: "Unit".into(),
                    },
                    2,
                ),
                bit(
                    "created",
                    Condition::TeamCreated {
                        team: "reserve".into(),
                    },
                    4,
                ),
                bit(
                    "empty",
                    Condition::NamedBuildingIsEmpty {
                        unit: "hero".into(),
                    },
                    8,
                ),
                bit(
                    "end",
                    Condition::TeamReachedWaypointsEnd {
                        team: "attackers".into(),
                        path: "p".into(),
                    },
                    16,
                ),
            ],
            &[],
        );
        w.named.push(("hero".into(), 1));
        let unit = w.index(1).unwrap();
        let o = w.objects[unit].as_mut().unwrap();
        o.has_body = true;
        o.last_damage_template = Some(1);
        w.step(|_| {});
        assert_eq!(counter(&w), 1);
        // A living unit of the name refuses the named spawn.
        let mut engine = w.scripts.take().unwrap();
        let spawn = Action::CreateObject {
            unit: "hero".into(),
            template: "Rock".into(),
            team: "attackers".into(),
            position: [20.0, 20.0, 0.0],
            angle: 0.0,
        };
        w.execute_actions(&mut engine, 2, &[spawn]);
        assert_eq!(w.objects().count(), 2);
        // A newly created team counts until its onCreate update clears it.
        let reserve = &mut w.teams.as_mut().unwrap().instances[3];
        (reserve.active, reserve.created) = (true, true);
        w.scripts = Some(engine);
        let before = counter(&w);
        w.step(|_| {});
        let created = counter(&w) - before;
        w.step(|_| {});
        let later = counter(&w) - before - created;
        assert_eq!((created, later), (1 + 4, 1));
        let mut engine = w.scripts.take().unwrap();
        let kill = Action::TeamKill {
            team: "attackers".into(),
        };
        w.execute_actions(&mut engine, 2, &[kill]);
        let gone = |w: &World, id| w.object(id).is_none_or(|o| o.actor.health <= 0.0);
        assert!(gone(&w, 1) && gone(&w, 3));
    }

    /// Source-derived doCreateObject without a unit name (an unnamed map object never
    /// blocks it: addObjectToCache skips empty names), Team::hasAnyObjects ignoring a
    /// dying member for TEAM_DESTROYED, and doMergeTeamIntoTeam's Object::setTeam
    /// handing each member to the target team's controlling player.
    #[test]
    fn unnamed_creation_dying_members_and_merge_ownership() {
        let destroyed = script(
            "gone",
            vec![Condition::TeamDestroyed {
                team: "team".into(),
            }],
            vec![add(1)],
        );
        let mut w = world(vec![destroyed], &[]);
        let terrain = Arc::new(
            crate::terrain::Terrain::new(16, 16, 0, vec![0; 256], vec![0; 32], vec![[15, 15]], 0)
                .unwrap(),
        );
        w.terrain = Some(terrain.clone());
        let water = crate::pathfinding::Water::new(vec![]).unwrap();
        let grid = crate::pathfinding::GroundGrid::new(terrain, water).unwrap();
        w.pathfinder = Some(crate::route::Pathfinder::new(&grid).unwrap());
        w.retained.move_specs = vec![None; w.templates.len()].into();
        let geometry = crate::partition::Geometry {
            shape: crate::partition::Shape::Sphere,
            small: true,
            major: 1.0,
            minor: 1.0,
        };
        let geometries = vec![geometry; w.templates.len()];
        w.enable_partition(40.0, &geometries).unwrap();
        w.name_object(3, "");
        let mut engine = w.scripts.take().unwrap();
        let create = Action::CreateObject {
            unit: "".into(),
            template: "Rock".into(),
            team: "attackers".into(),
            position: [20.0, 20.0, 0.0],
            angle: 0.0,
        };
        w.execute_actions(&mut engine, 2, &[create]);
        assert_eq!(w.objects().count(), 3, "the unnamed creation is made");
        let merge = Action::TeamMerge {
            source: "attackers".into(),
            target: "team".into(),
        };
        w.execute_actions(&mut engine, 2, &[merge]);
        assert_eq!(w.object(1).unwrap().actor.player, 1000);
        assert_eq!(w.object(3).unwrap().actor.player, 1000);
        // "team" now holds them all, and all dying (no health) leaves it destroyed.
        let created = w.objects().map(|o| o.actor.id).max().unwrap();
        for id in [1, 3, created] {
            let index = w.index(id).unwrap();
            let o = w.objects[index].as_mut().unwrap();
            (o.has_body, o.actor.health) = (true, 0.0);
        }
        w.scripts = Some(engine);
        w.step(|_| {});
        assert_eq!(counter(&w), 1, "dying members do not keep the team alive");
    }

    /// Source-derived doMergeTeamIntoTeam into a non-singleton team that has no
    /// instance yet: TheTeamFactory->findTeam makes an inactive one, the members join
    /// it and it is activated (md_gla04's "Garrison Buildings" and "If Captured").
    #[test]
    fn a_merge_creates_the_missing_target_team() {
        let mut w = world(vec![], &[]);
        std::sync::Arc::make_mut(w.players.as_mut().unwrap()).teams[3].singleton = false;
        w.teams.as_mut().unwrap().instances[3].removed = true;
        let mut engine = w.scripts.take().unwrap();
        let merge = Action::TeamMerge {
            source: "attackers".into(),
            target: "reserve".into(),
        };
        w.execute_actions(&mut engine, 2, &[merge]);
        assert_eq!(w.team_name(1), Some("reserve"));
        assert_eq!(w.team_name(3), Some("reserve"));
        let teams = w.teams.as_ref().unwrap();
        let created = teams.instances.len() - 1;
        assert!(created > 3 && teams.instances[created].prototype == 3);
        assert!(teams.instances[created].active && !teams.instances[created].removed);
    }

    /// Source-derived GameLogic::setControlBarOverride through the scripts (removal of
    /// the button's slot, a 1-based added slot), NAMED_CUSTOM_COLOR, the radar event
    /// and flash requests, isSpeechComplete's first-test start and one-time hold,
    /// evaluateNamedDiscovered's held exclusion and DISABLE/ENABLE_INPUT.
    #[test]
    fn command_bar_overrides_colors_flashes_speech_and_discovery() {
        let mut w = world(vec![], &[]);
        let button = |name: &str| crate::command::Button {
            name: name.into(),
            command: "SPECIAL_POWER".into(),
            upgrade: None,
            object: None,
            special_power: None,
            options: vec![],
            sciences: vec![],
            weapon_slot: 0,
            max_shots: 0,
        };
        let mut sets = crate::command::Sets::default();
        sets.templates.insert("Unit".into(), "UnitSet".into());
        sets.named.insert(
            "UnitSet".into(),
            vec![(1, "Fire".into()), (2, "Stop".into())],
        );
        w.enable_command_buttons(vec![button("Fire"), button("Stop"), button("New")], sets)
            .unwrap();
        w.named.push(("hero".into(), 1));
        let mut engine = w.scripts.take().unwrap();
        let bar = |button: &str, slot| Action::CommandBarButton {
            button: button.into(),
            template: "Unit".into(),
            slot,
        };
        w.execute_actions(
            &mut engine,
            2,
            &[
                bar("Fire", None),
                bar("Fire", None),
                bar("New", Some(5)),
                bar("Missing", Some(6)),
                bar("Stop", Some(19)),
                Action::NamedCustomColor {
                    unit: "hero".into(),
                    color: 0xFF10_2030u32 as i32,
                },
                Action::RadarEvent {
                    at: crate::scripts::RadarAt::Unit {
                        unit: "hero".into(),
                    },
                    kind: 4,
                },
                Action::Flash {
                    target: "attackers".into(),
                    team: true,
                    seconds: 3,
                    white: true,
                },
                Action::Input { enabled: false },
            ],
        );
        let set: Vec<(usize, String)> = w.command_set_buttons(1);
        assert_eq!(set, [(2, "Stop".into()), (5, "New".into())]);
        assert_eq!(w.object(1).unwrap().custom_color, Some(0xFF10_2030));
        assert_eq!(engine.radar_events, [(0, [5.5, 5.5, 0.0], 4)]);
        // Six half-second flashes for both members, newest first.
        let flashes: Vec<(u32, i32)> = engine.flashes.iter().map(|f| (f.1, f.2)).collect();
        assert_eq!(flashes, [(3, 6), (1, 6)]);
        assert!(engine.ending.input_disabled);
        // A 100 ms speech completes on the third frame after its first test, once.
        engine.audio_lengths = vec![("Line".into(), 100)];
        let done: Vec<bool> = (10..15)
            .map(|now| engine.audio_completed("Line", true, now))
            .collect();
        assert_eq!(done, [false, false, false, true, false]);
        // Without shroud a unit is discovered unless held.
        let discovered = |w: &World| w.discovered_by(w.object(1).unwrap(), 1000);
        assert!(discovered(&w));
        let unit = w.index(1).unwrap();
        w.objects[unit].as_mut().unwrap().held = true;
        assert!(!discovered(&w));
    }

    /// Source-derived player-attacked, building-entered, sighted, object-status and
    /// build-facility conditions; a unit's sequential script running while idle and
    /// stopping; attack priorities by KindOf; buildability, stealth, ownership and
    /// attack-team orders (ScriptActions / ScriptConditions).
    #[test]
    fn unit_sequences_sightings_statuses_ownership_and_stealth() {
        use crate::scripts::ObjectStatus;
        let bit = |name: &str, c, value| script(name, vec![c], vec![add(value)]);
        let sighted = |relation, types: Option<&str>| Condition::Sighted {
            unit: "hero".into(),
            player: "ai".into(),
            relation,
            types: types.map(Into::into),
        };
        let status = |status, all| Condition::TeamHasStatus {
            team: "attackers".into(),
            status,
            all,
        };
        let mut sequence = script("seq", vec![], vec![add(1 << 10), add(1 << 11)]);
        sequence.active = false;
        let mut w = world(
            vec![
                bit(
                    "attacked",
                    Condition::PlayerAttackedByPlayer {
                        player: "ai".into(),
                        attacker: "".into(),
                    },
                    1,
                ),
                bit(
                    "entered",
                    Condition::BuildingEnteredBy {
                        unit: "rock".into(),
                        player: "ai".into(),
                    },
                    2,
                ),
                bit("allies", sighted(Some(2), None), 4),
                bit("enemies", sighted(Some(0), None), 8),
                bit("rock", sighted(None, Some("Rock")), 16),
                bit("some", status(ObjectStatus::CarBomb, false), 32),
                bit("all", status(ObjectStatus::CarBomb, true), 64),
                bit(
                    "facilities",
                    Condition::AllBuildFacilitiesDestroyed {
                        player: "ai".into(),
                    },
                    128,
                ),
                bit("destroyed", status(ObjectStatus::Destroyed, false), 256),
                bit("sold", status(ObjectStatus::Sold, false), 1 << 12),
                bit("wet", status(ObjectStatus::Wet, false), 1 << 13),
                sequence,
            ],
            &[],
        );
        w.named.push(("hero".into(), 1));
        w.named.push(("rock".into(), 3));
        w.attacked_by.push((2, 1000));
        let rock = w.index(3).unwrap();
        let o = w.objects[rock].as_mut().unwrap();
        o.car_bomb = true;
        o.sold = true;
        o.contain = Some(crate::objects::contain::ContainState {
            entered: Some((2, 0)),
            ..Default::default()
        });
        w.step(|_| {});
        assert_eq!(counter(&w), 1 + 2 + 4 + 16 + 32 + 128 + (1 << 12));
        let mut engine = w.scripts.take().unwrap();
        w.execute_actions(
            &mut engine,
            2,
            &[
                Action::UnitSequentialScript {
                    unit: "hero".into(),
                    script: "seq".into(),
                    loops: 0,
                },
                Action::SetAttackPriorityKindOf {
                    set: "s".into(),
                    kind: "VEHICLE".into(),
                    priority: 7,
                },
                Action::NamedApplyAttackPrioritySet {
                    unit: "hero".into(),
                    set: "s".into(),
                },
                Action::ModifyBuildability {
                    template: "Unit".into(),
                    status: 3,
                },
                Action::SetStealthEnabled {
                    target: "attackers".into(),
                    team: true,
                    enabled: false,
                },
                Action::ChooseVictimAlwaysNormal { on: true },
            ],
        );
        assert!(engine.choose_victim_always_normal);
        w.scripts = Some(engine);
        // The idle unit runs both steps in one frame (after the scripts' own pass).
        let before = counter(&w);
        w.step(|_| {});
        // The entered mask showed to one script pass only.
        assert_eq!(
            counter(&w) - before,
            (1 << 10) + (1 << 11) + (1 << 12) + 1 + 4 + 16 + 32 + 128
        );
        assert!(w.script_engine().unwrap().sequential.is_empty());
        let sets = &w.teams.as_ref().unwrap().attack_sets;
        let set = sets.iter().position(|s| s.name == "s").unwrap();
        assert_eq!(sets[set].priorities.get("Unit"), Some(&7));
        assert_eq!(sets[set].priorities.get("Rock"), None);
        assert_eq!(w.object(1).unwrap().attack_info, Some(set));
        // BSTATUS_ONLY_BY_AI: the computer player may build it.
        assert!(w.can_build_status(2, 0));
        assert!(w.object(1).unwrap().script_unstealthed && w.object(3).unwrap().script_unstealthed);
        let mut engine = w.scripts.take().unwrap();
        w.execute_actions(
            &mut engine,
            2,
            &[Action::AttackTeam {
                attacker: "hero".into(),
                named: true,
                victim: "attackers".into(),
            }],
        );
        let ai = w.object(1).unwrap().ai.as_ref().unwrap();
        assert_eq!(ai.state(), Some(crate::ai::AI_ATTACK_SQUAD));
        w.execute_actions(
            &mut engine,
            2,
            &[Action::NamedTransferOwnership {
                unit: "hero".into(),
                player: "".into(),
            }],
        );
        assert_eq!(w.object(1).unwrap().actor.player, 1000);
        // Object::setOrRestoreTeam runs onCapture, whose aiIdle stops the attack.
        let ai = w.object(1).unwrap().ai.as_ref().unwrap();
        assert_eq!(ai.state(), Some(crate::ai::AI_IDLE));
        // Transferred, the unit still sights the AI's rock, but no longer as an ally.
        w.scripts = Some(engine);
        let before = counter(&w);
        w.step(|_| {});
        assert_eq!((counter(&w) - before) & (4 | 8 | 16), 16);
    }

    /// Source-derived object panel flags (changeObjectPanelFlagForSingleObject), the
    /// building-count conditions, PLAYER_HUNT's all-hunt, PLAYER_KILL and the client
    /// requests of the special power display, audio removal and FPS limit.
    #[test]
    fn panel_flags_building_counts_player_hunt_and_kill() {
        use crate::scripts::{Setting, UiRequest};
        let few = |count, faction| Condition::PlayerFewBuildings {
            player: "ai".into(),
            count,
            faction,
        };
        let mut w = world(
            vec![
                script("none", vec![few(0, false)], vec![add(1)]),
                script("faction", vec![few(0, true)], vec![add(2)]),
            ],
            &[],
        );
        w.named.push(("hero".into(), 1));
        w.named.push(("rock".into(), 3));
        w.step(|_| {});
        assert_eq!(counter(&w), 3);
        let flag = |target: &str, flag: &str, on| Action::ObjectPanelFlag {
            target: target.into(),
            team: false,
            flag: flag.into(),
            on,
        };
        let mut engine = w.scripts.take().unwrap();
        w.execute_actions(
            &mut engine,
            2,
            &[
                flag("hero", "Enabled", false),
                flag("hero", "Player Targetable", true),
                flag("hero", "AI Recruitable", false),
                flag("rock", "AI Recruitable", false),
                flag("rock", "Indestructible", true),
                flag("rock", "Unsellable", true),
                Action::NamedSpecialPowerDisplay {
                    unit: "hero".into(),
                    show: false,
                },
                Action::AudioRemove { event: None },
                Action::SetPresentation {
                    setting: Setting::FpsLimit { fps: 45 },
                },
            ],
        );
        let hero = w.object(1).unwrap();
        assert!(hero.script_status().disabled && hero.disabled(w.tick));
        assert!(hero.script_status().targetable && hero.unrecruitable);
        let rock = w.object(3).unwrap();
        // No AI to mark, no ActiveBody to keep the flag.
        assert!(!rock.unrecruitable && !rock.indestructible && rock.script_status().unsellable);
        assert_eq!(
            engine.ui.last().map(|r| &r.1),
            Some(&UiRequest::SuperweaponHidden {
                object: 1,
                hidden: true
            })
        );
        assert_eq!(engine.audio_removals, [None]);
        assert_eq!(engine.presentation.fps_limit, Some(45));
        w.execute_actions(
            &mut engine,
            2,
            &[
                flag("hero", "Enabled", true),
                Action::PlayerHunt {
                    player: "ai".into(),
                },
            ],
        );
        let hero = w.object(1).unwrap();
        assert!(!hero.disabled(w.tick));
        assert_eq!(hero.ai.as_ref().unwrap().state(), Some(crate::ai::AI_HUNT));
        assert!(w.hunting_players.contains(&2));
        w.execute_actions(
            &mut engine,
            2,
            &[Action::PlayerKill {
                player: "ai".into(),
            }],
        );
        let gone = |w: &World, id| w.object(id).is_none_or(|o| o.actor.health <= 0.0);
        assert!(gone(&w, 1) && gone(&w, 3));
    }

    /// Source-derived: ScriptConditions' named-unit, team-state and outside-area
    /// tests, and ScriptActions' named orders, team states, booby traps, hulk
    /// lifetime, topple direction, scoring and skill set selection.
    #[test]
    fn named_orders_team_states_booby_traps_and_overrides() {
        use super::super::scripts::Eval;
        let mut w = world(vec![], &[]);
        let terrain = Arc::new(
            crate::terrain::Terrain::new(16, 16, 0, vec![0; 256], vec![0; 32], vec![[15, 15]], 0)
                .unwrap(),
        );
        w.terrain = Some(terrain.clone());
        let water = crate::pathfinding::Water::new(vec![]).unwrap();
        let grid = crate::pathfinding::GroundGrid::new(terrain, water).unwrap();
        w.pathfinder = Some(crate::route::Pathfinder::new(&grid).unwrap());
        w.retained.move_specs = vec![None; 3].into();
        let geometry = |shape, major, minor| crate::partition::Geometry {
            shape,
            small: true,
            major,
            minor,
        };
        use crate::partition::Shape;
        w.enable_partition(
            40.0,
            &[
                geometry(Shape::Sphere, 1.0, 1.0),
                geometry(Shape::Box, 4.0, 2.0),
                geometry(Shape::Sphere, 1.0, 1.0),
            ],
        )
        .unwrap();
        w.named.push(("hero".into(), 1));
        w.named.push(("rock".into(), 3));
        w.named.push(("ghost".into(), 99));
        w.enable_waypoints(vec![Waypoint {
            position: [5.5, 40.0],
            name: "north".into(),
            labels: Default::default(),
            links: vec![],
        }]);
        if let Some(registry) = w.players.as_mut() {
            Arc::make_mut(registry).players[1].kind = Kind::Human;
        }
        w.selections.insert(2, vec![1]);
        w.set_ai_skill_sets(2, vec![vec![]; 5]);
        let mut engine = w.scripts.take().unwrap();
        let mut key = 0;
        let mut holds = |w: &mut World, engine: &mut Engine, c: Condition| {
            key += 1;
            matches!(
                w.evaluate_condition(engine, 2, ("t", key, 0), &c),
                Eval::Value(true)
            )
        };
        let unit = |unit: &str| unit.to_string();
        assert!(holds(
            &mut w,
            &mut engine,
            Condition::NamedCreated { unit: unit("hero") }
        ));
        assert!(!holds(
            &mut w,
            &mut engine,
            Condition::NamedCreated { unit: unit("none") }
        ));
        assert!(!holds(
            &mut w,
            &mut engine,
            Condition::NamedDying { unit: unit("hero") }
        ));
        assert!(holds(
            &mut w,
            &mut engine,
            Condition::NamedTotallyDead {
                unit: unit("ghost")
            }
        ));
        assert!(!holds(
            &mut w,
            &mut engine,
            Condition::NamedTotallyDead { unit: unit("hero") }
        ));
        assert!(!holds(
            &mut w,
            &mut engine,
            Condition::NamedTotallyDead { unit: unit("none") }
        ));
        assert!(holds(
            &mut w,
            &mut engine,
            Condition::NamedSelected { unit: unit("hero") }
        ));
        assert!(!holds(
            &mut w,
            &mut engine,
            Condition::NamedSelected { unit: unit("rock") }
        ));
        let outside = |area: &str| Condition::PlayerHasUnitsInArea {
            player: "ai".into(),
            area: area.into(),
            outside: true,
        };
        assert!(!holds(&mut w, &mut engine, outside("zone")));
        assert!(!holds(&mut w, &mut engine, outside("nowhere")));
        let state = |team: &str, not| Condition::TeamStateIs {
            team: team.into(),
            state: "alpha".into(),
            not,
        };
        assert!(!holds(&mut w, &mut engine, state("attackers", false)));
        let ai_state = |w: &World| w.object(1).unwrap().ai.as_ref().unwrap().state();
        w.execute_actions(
            &mut engine,
            2,
            &[
                Action::TeamSetState {
                    team: "attackers".into(),
                    state: "alpha".into(),
                },
                Action::Face {
                    who: unit("hero"),
                    team: false,
                    at: "north".into(),
                    waypoint: true,
                },
            ],
        );
        assert!(holds(&mut w, &mut engine, state("attackers", false)));
        assert!(!holds(&mut w, &mut engine, state("attackers", true)));
        assert!(!holds(&mut w, &mut engine, state("reserve", true)));
        assert_eq!(ai_state(&w), Some(crate::ai::AI_FACE_POSITION));
        let order = |w: &mut World, engine: &mut Engine, action| {
            w.execute_actions(engine, 2, &[action]);
            ai_state(w)
        };
        let attack = Action::NamedAttackArea {
            unit: unit("hero"),
            area: "zone".into(),
        };
        assert_eq!(
            order(&mut w, &mut engine, attack),
            Some(crate::ai::AI_ATTACK_AREA)
        );
        let stop = Action::NamedStop { unit: unit("hero") };
        assert_eq!(order(&mut w, &mut engine, stop), Some(crate::ai::AI_IDLE));
        let wander = Action::TeamWanderInPlace {
            team: "attackers".into(),
        };
        // Without a locomotor the wander's move fails over to its paired state.
        assert_eq!(
            order(&mut w, &mut engine, wander),
            Some(crate::ai::AI_MOVE_AWAY_FROM_REPULSORS)
        );
        w.execute_actions(
            &mut engine,
            2,
            &[
                Action::HulkLifetime { seconds: 2.5 },
                Action::NamedToppleDirection {
                    unit: unit("rock"),
                    direction: [0.0, 2.0, 0.0],
                },
                Action::Scoring { enabled: false },
                Action::PlayerSelectSkillset {
                    player: "ai".into(),
                    skillset: 3,
                },
                Action::TeamSetBoobyTrapped {
                    template: "Trap".into(),
                    team: "attackers".into(),
                },
            ],
        );
        assert_eq!(w.hulk_lifetime, Some(75));
        assert_eq!(w.adjust_topple_direction(3, [1.0, 0.0]), [0.0, 1.0]);
        assert_eq!(w.adjust_topple_direction(1, [1.0, 0.0]), [1.0, 0.0]);
        assert!(w.scoring_disabled);
        w.score_built(1, true);
        assert!(w.scores.is_empty());
        assert_eq!(w.ai_skills[&2].0, Some(2));
        // The rock's trap sits on its box's perimeter on the ground; the hero's sphere
        // puts it at the center, riding the roof.
        let trap = |target| {
            w.objects()
                .find(|o| o.sticky_target == Some(target))
                .map(|o| (o.position, o.team_instance))
                .unwrap()
        };
        let ([x, y, z], team) = trap(3);
        let (dx, dy) = ((x - 50.5).abs(), (y - 50.5).abs());
        assert!(
            (dx - 4.0).abs() < 1e-4 && dy <= 2.0 + 1e-4
                || (dy - 2.0).abs() < 1e-4 && dx <= 4.0 + 1e-4
        );
        assert_eq!((z, team), (0.0, Some(2)));
        assert_eq!(trap(1), ([5.5, 5.5, 0.0], Some(2)));
        assert!(w.object(3).unwrap().booby_trapped && w.object(1).unwrap().booby_trapped);
        w.execute_actions(
            &mut engine,
            2,
            &[
                Action::HulkLifetime { seconds: -1.0 },
                Action::Scoring { enabled: true },
                Action::PlayerSelectSkillset {
                    player: "ai".into(),
                    skillset: 9,
                },
                Action::TeamDelete {
                    team: "attackers".into(),
                    living: true,
                },
            ],
        );
        assert_eq!(w.hulk_lifetime, None);
        assert!(!w.scoring_disabled);
        assert_eq!(w.ai_skills[&2].0, Some(0));
        w.step(|_| {});
        assert!(w.object(1).is_none() && w.object(3).is_none());
        assert!(holds(
            &mut w,
            &mut engine,
            Condition::NamedTotallyDead { unit: unit("hero") }
        ));
        assert!(!holds(
            &mut w,
            &mut engine,
            Condition::NamedCreated { unit: unit("hero") }
        ));
    }

    /// Source-derived: ScriptActions' face, guard, exit and idle orders,
    /// SpecialPowerModule::pauseCountdown through the countdown actions,
    /// ScriptEngine::adjustTimer and setPriorityDefault, and the partial command
    /// button wait.
    #[test]
    fn faces_guards_exits_timers_and_power_pauses() {
        let mut w = world(vec![], &[]);
        w.named.push(("hero".into(), 1));
        w.named.push(("rock".into(), 3));
        let power: crate::special_power::Template = serde_json::from_str(
            r#"{"name": "Power", "reload": 300, "shared": false, "science": null}"#,
        )
        .unwrap();
        Arc::make_mut(&mut w.retained.special_powers).insert("Power".into(), power);
        let hero = w.index(1).unwrap();
        w.objects[hero]
            .as_mut()
            .unwrap()
            .special_powers
            .push(crate::special_power::Timer {
                power: "Power".into(),
                available_on: 100,
                ..Default::default()
            });
        let mut engine = w.scripts.take().unwrap();
        let ai_state = |w: &World| w.object(1).unwrap().ai.as_ref().unwrap().state();
        let mut order = |w: &mut World, action| {
            w.execute_actions(&mut engine, 2, &[action]);
            ai_state(w)
        };
        let face = Action::Face {
            who: "attackers".into(),
            team: true,
            at: "rock".into(),
            waypoint: false,
        };
        assert_eq!(order(&mut w, face), Some(crate::ai::AI_FACE_OBJECT));
        let guard = Action::NamedGuard {
            unit: "hero".into(),
        };
        assert_eq!(order(&mut w, guard), Some(crate::ai::AI_GUARD));
        let stop = Action::NamedStop {
            unit: "hero".into(),
        };
        assert_eq!(order(&mut w, stop), Some(crate::ai::AI_IDLE));
        let guard = Action::TeamGuardObject {
            team: "attackers".into(),
            unit: "rock".into(),
        };
        assert_eq!(order(&mut w, guard), Some(crate::ai::AI_GUARD));
        // An uncontained unit has nothing to exit.
        let exit = Action::ExitBuilding {
            who: "hero".into(),
            team: false,
        };
        assert_eq!(order(&mut w, exit), Some(crate::ai::AI_GUARD));
        let pause = |pause| Action::NamedPauseSpecialPower {
            unit: "hero".into(),
            power: "Power".into(),
            pause,
        };
        let timer = |w: &World| w.object(1).unwrap().special_powers[0].clone();
        order(&mut w, pause(true));
        order(&mut w, pause(true));
        assert_eq!((timer(&w).paused, timer(&w).paused_on), (2, w.tick));
        order(&mut w, pause(false));
        w.tick += 7;
        order(&mut w, pause(false));
        order(&mut w, pause(false));
        assert_eq!((timer(&w).paused, timer(&w).available_on), (0, 107));
        let adjust = |seconds, add| Action::AdjustSecondsTimer {
            counter: "t".into(),
            seconds,
            add,
        };
        let value = |w: &mut World, engine: &mut Engine, action| {
            w.execute_actions(engine, 2, &[action]);
            engine.counter("t").value
        };
        let mut engine = Engine::default();
        assert_eq!(value(&mut w, &mut engine, adjust(1.5, true)), 45);
        assert_eq!(value(&mut w, &mut engine, adjust(0.51, false)), 30);
        let default = Action::SetDefaultAttackPriority {
            set: "set".into(),
            priority: 7,
        };
        w.execute_actions(&mut engine, 2, &[default]);
        let sets = &w.teams.as_ref().unwrap().attack_sets;
        assert_eq!((sets[0].name.as_str(), sets[0].default), ("set", 7));
    }

    /// Source-derived ParticleUplinkCannonUpdate scripted waypoint mode: the beam
    /// starts at the path's waypoint, drives at the fast speed to a random link, and
    /// on reaching it heads to one of that waypoint's links.
    #[test]
    fn scripted_particle_beam_follows_its_waypoint_path() {
        let mut w = world(vec![], &[]);
        w.terrain = Some(Arc::new(
            crate::terrain::Terrain::new(16, 16, 0, vec![0; 256], vec![0; 32], vec![[15, 15]], 0)
                .unwrap(),
        ));
        let waypoint = |y: f32, name: &str, link| Waypoint {
            position: [10.0, y],
            name: name.into(),
            labels: Default::default(),
            links: vec![link],
        };
        w.enable_waypoints(vec![waypoint(10.0, "a", 1), waypoint(40.0, "b", 0)]);
        let hero = w.index(1).unwrap();
        w.objects[hero]
            .as_mut()
            .unwrap()
            .modules
            .push(ModuleData::ParticleCannon {
                tag: "cannon".into(),
                data: super::payload::CannonData {
                    power: "Power".into(),
                    begin_charge: 0,
                    raise_antenna: 0,
                    ready_delay: 0,
                    firing: 100,
                    travel: 0,
                    grow: 0,
                    damage_per_second: 0.0,
                    pulses: 1,
                    damage_type: crate::damage_types::DamageType::Explosion,
                    death_type: "NORMAL".into(),
                    radius: 0.0,
                    swath_distance: 0.0,
                    swath_amplitude: 0.0,
                    remnant: None,
                    scorch_marks: 0,
                    reveal_range: 0.0,
                    driving_speed: 30.0,
                    fast_driving_speed: 300.0,
                    double_click_delay: 0,
                },
            });
        w.fire_particle_cannon_on_path(hero, 0);
        let beam = |w: &World| w.objects[hero].as_ref().unwrap().beam.unwrap();
        let step = |w: &mut World| {
            w.tick += 1;
            w.update_beams(&mut |_| {});
            let b = beam(w);
            (b.current[1], b.driving.unwrap().waypoint)
        };
        assert_eq!(beam(&w).current[..2], [10.0, 10.0]);
        assert_eq!(step(&mut w), (20.0, Some(1)));
        assert_eq!(step(&mut w), (30.0, Some(1)));
        assert_eq!(step(&mut w), (40.0, Some(1)));
        // Arrived: the next waypoint is the link back, and the beam turns there.
        assert_eq!(step(&mut w), (40.0, Some(0)));
        assert_eq!(step(&mut w), (30.0, Some(0)));
    }

    /// Source-derived doTeamSetUnmanned, evaluateSkirmishUnownedFactionUnitComparison,
    /// deleteAllUnmanned, evaluateUnitHasEmptied's previous-frame record,
    /// doTeamRemoveAllOverrideRelations and doSetStoppingDistance's early return.
    /// Source-derived doNamedEmoticon, doTeamEmoticon (every member, seconds
    /// truncated to frames) and doForceObjectSelection (the team's member of the
    /// template with the lowest ID; none without one) as client requests.
    #[test]
    fn emoticons_and_forced_selection_reach_the_client() {
        use crate::scripts::UiRequest;
        let mut w = world(vec![], &[]);
        w.named.push(("hero".into(), 1));
        let mut engine = w.scripts.take().unwrap();
        let actions = [
            Action::NamedEmoticon {
                unit: "hero".into(),
                emoticon: "Emoticon_Alarm".into(),
                seconds: 1.51,
            },
            Action::TeamEmoticon {
                team: "attackers".into(),
                emoticon: "Emoticon_Happy".into(),
                seconds: -1.0,
            },
            Action::ForceSelect {
                team: "attackers".into(),
                template: "Rock".into(),
                center: true,
                sound: "Select".into(),
            },
            Action::ForceSelect {
                team: "attackers".into(),
                template: "Tree".into(),
                center: false,
                sound: String::new(),
            },
        ];
        w.execute_actions(&mut engine, 2, &actions);
        let emoticon = |object, name: &str, frames| UiRequest::Emoticon {
            object,
            name: name.into(),
            frames,
        };
        let requests: Vec<_> = engine.ui.iter().map(|(_, r)| r.clone()).collect();
        assert_eq!(
            requests,
            [
                emoticon(1, "Emoticon_Alarm", 45),
                // The team's members, newest first.
                emoticon(3, "Emoticon_Happy", -30),
                emoticon(1, "Emoticon_Happy", -30),
                UiRequest::ForceSelect {
                    object: 3,
                    center: true,
                    sound: "Select".into(),
                },
            ]
        );
    }

    #[test]
    fn unmanned_units_emptied_transports_and_override_relations() {
        use super::super::scripts::Eval;
        let mut w = world(vec![], &[]);
        w.named.push(("hero".into(), 1));
        w.named.push(("rock".into(), 3));
        let mut engine = w.scripts.take().unwrap();
        let mut key = 0;
        let mut holds = |w: &mut World, engine: &mut Engine, c: Condition| {
            key += 1;
            matches!(
                w.evaluate_condition(engine, 2, ("t", key, 0), &c),
                Eval::Value(true)
            )
        };
        let unowned = |count| Condition::UnownedFactionUnits {
            comparison: crate::scripts::Comparison::Equal,
            count,
        };
        assert!(holds(&mut w, &mut engine, unowned(0)));
        // A rider on the rock: the first check records it, an empty rock on the
        // next frame has emptied, and every check that frame agrees.
        let rock = w.index(3).unwrap();
        w.objects[rock].as_mut().unwrap().contain = Some(crate::objects::contain::ContainState {
            riders: vec![1],
            ..Default::default()
        });
        let emptied = || Condition::UnitEmptied {
            unit: "rock".into(),
        };
        assert!(!holds(&mut w, &mut engine, emptied()));
        w.tick += 1;
        w.objects[rock].as_mut().unwrap().contain = None;
        assert!(holds(&mut w, &mut engine, emptied()));
        assert!(holds(&mut w, &mut engine, emptied()));
        w.tick += 1;
        assert!(!holds(&mut w, &mut engine, emptied()));
        // Override relations go.
        let attackers = w.script_team(&engine, "attackers").unwrap();
        let relations = |w: &mut World| {
            let i = &mut w.teams.as_mut().unwrap().instances[attackers as usize];
            (i.relations.len(), i.player_relations.len())
        };
        let i = &mut w.teams.as_mut().unwrap().instances[attackers as usize];
        i.relations.insert(0, crate::players::Relationship::Allies);
        i.player_relations
            .insert(1000, crate::players::Relationship::Allies);
        let remove = Action::TeamRemoveAllOverrideRelations {
            team: "attackers".into(),
        };
        w.execute_actions(&mut engine, 2, &[remove]);
        assert_eq!(relations(&mut w), (0, 0));
        // The rock has no AI: the team action stops there without failing.
        let stop = Action::SetStoppingDistance {
            target: "attackers".into(),
            team: true,
            distance: 20.0,
        };
        w.execute_actions(&mut engine, 2, &[stop]);
        // The team is unmanned onto the neutral player and then deleted.
        let unman = Action::SetUnmanned {
            target: "attackers".into(),
            team: true,
        };
        w.execute_actions(&mut engine, 2, &[unman]);
        assert!(
            w.objects()
                .all(|o| o.unmanned && o.actor.player == MAP_PLAYER_BASE)
        );
        assert!(holds(&mut w, &mut engine, unowned(2)));
        w.execute_actions(&mut engine, 2, &[Action::DeleteAllUnmanned]);
        assert_eq!(w.pending_destroy, vec![1, 3]);
    }

    /// Source-derived evaluateBridgeBroken / evaluateBridgeRepaired: only in a frame
    /// whose bridge damage states changed, and only for that bridge's new state;
    /// TerrainLogic::update clears the frame's flag.
    #[test]
    fn bridge_conditions_see_only_this_frames_changes() {
        use super::super::scripts::Eval;
        let mut w = world(vec![], &[]);
        w.named.push(("bridge".into(), 3));
        w.bridge_infos.push(crate::objects::landmark::Info {
            object: 3,
            rubble: true,
            changed: true,
        });
        let mut engine = w.scripts.take().unwrap();
        let mut key = 0;
        let mut holds = |w: &mut World, broken| {
            key += 1;
            let c = Condition::BridgeChanged {
                bridge: "bridge".into(),
                broken,
            };
            matches!(
                w.evaluate_condition(&mut engine, 2, ("t", key, 0), &c),
                Eval::Value(true)
            )
        };
        assert!(!holds(&mut w, true));
        w.bridges_changed = true;
        assert!(holds(&mut w, true) && !holds(&mut w, false));
        w.bridge_infos[0].rubble = false;
        assert!(holds(&mut w, false));
        w.update_water();
        assert!(!holds(&mut w, false));
    }

    /// Source-derived TerrainLogic::changeWaterHeightOverTime, update and
    /// setWaterHeight: the polygon rises a step per frame to its integer target,
    /// classifyMap turns the drowned cells to CELL_WATER, rising water damages
    /// what it covers only on whole seconds, and WATER_CHANGE_HEIGHT drowns at
    /// once; RADAR_DISABLE hides the radar unless it is forced.
    #[test]
    fn water_tables_rise_reclassify_and_drown() {
        use crate::pathfinding::{CELL_CLEAR, CELL_WATER, GroundGrid, Water, WaterPolygon};
        let mut w = world(vec![], &[]);
        let terrain = Arc::new(
            crate::terrain::Terrain::new(
                16,
                16,
                0,
                vec![0; 16 * 16],
                vec![0; 2 * 16],
                vec![[15, 15]],
                0,
            )
            .unwrap(),
        );
        w.terrain = Some(terrain.clone());
        let lake = WaterPolygon {
            id: 1,
            points: vec![[0, 0, 0], [40, 0, 0], [40, 40, 0], [0, 40, 0]],
            name: "Lake".into(),
        };
        let grid = GroundGrid::new(terrain, Water::new(vec![lake]).unwrap()).unwrap();
        w.pathfinder = Some(crate::route::Pathfinder::new(&grid).unwrap());
        w.named.push(("hero".into(), 1));
        let hero = w.index(1).unwrap();
        let o = w.objects[hero].as_mut().unwrap();
        (o.actor.health, o.max_health) = (1000.0, 1000.0);
        let kind = |w: &World| w.pathfinder().unwrap().cell_kind(1, 1).unwrap().0;
        assert_eq!(kind(&w), CELL_CLEAR);
        let mut engine = w.scripts.take().unwrap();
        let rise = Action::WaterChangeHeight {
            water: "Lake".into(),
            height: 9.0,
            seconds: Some(0.1),
            damage: 10.0,
        };
        w.execute_actions(&mut engine, 2, &[rise]);
        let health = |w: &World| w.object(1).unwrap().actor.health;
        // Three frames of 3: no damage off the second, then the final step's.
        w.tick = 1;
        for _ in 0..2 {
            w.update_water();
            w.tick += 1;
        }
        assert_eq!(kind(&w), CELL_WATER);
        assert_eq!(health(&w), 1000.0);
        w.update_water();
        assert_eq!(w.water_height(0), 9.0);
        assert_eq!(health(&w), 990.0);
        assert!(w.water_updates.is_empty());
        let drop = Action::WaterChangeHeight {
            water: "Lake".into(),
            height: -2.0,
            seconds: None,
            damage: 999_999.9,
        };
        w.execute_actions(&mut engine, 2, &[drop]);
        assert_eq!(kind(&w), CELL_CLEAR);
        assert_eq!(health(&w), 990.0);
        let flood = Action::WaterChangeHeight {
            water: "Lake".into(),
            height: 3.0,
            seconds: None,
            damage: 999_999.9,
        };
        w.execute_actions(&mut engine, 2, &[flood]);
        assert!(health(&w) <= 0.0);
        w.radar_hidden = false;
        w.execute_actions(&mut engine, 2, &[Action::RadarHidden { hidden: true }]);
        assert!(!w.radar_on(Some(2)));
        w.radar_forced = true;
        assert!(w.radar_on(Some(2)));
    }

    /// Source-derived TerrainLogic::setActiveBoundary through MAP_SWITCH_BORDER: the
    /// partition and shroud grids follow the new extent, units look again from it,
    /// and a zero-sized or current boundary changes nothing.
    #[test]
    fn map_border_switch_rebuilds_partition_and_shroud() {
        let mut w = world(vec![], &[]);
        let terrain = crate::terrain::Terrain::new(
            32,
            32,
            0,
            vec![0; 32 * 32],
            vec![0; 4 * 32],
            vec![[10, 10], [0, 20], [30, 30]],
            0,
        )
        .unwrap();
        w.terrain = Some(Arc::new(terrain));
        let geometry = crate::partition::Geometry {
            shape: crate::partition::Shape::Sphere,
            small: true,
            major: 1.0,
            minor: 1.0,
        };
        w.enable_partition(40.0, &[geometry; 3]).unwrap();
        w.enable_shroud(vec![(30.0, 0.0), (0.0, 0.0), (0.0, 0.0)], 30, &[])
            .unwrap();
        let counts = |w: &World| w.shroud().unwrap().grid().0;
        assert_eq!(counts(&w), [3, 3]);
        w.objects[w.lookup[1].unwrap() as usize]
            .as_mut()
            .unwrap()
            .actor
            .health = 100.0;
        w.handle_shroud(1);
        assert_eq!(
            w.shroud().unwrap().status(2, [0, 0]),
            crate::shroud::Status::Clear
        );
        let mut engine = w.scripts.take().unwrap();
        let switch = |w: &mut World, engine: &mut Engine, index| {
            w.execute_actions(engine, 2, &[Action::MapSwitchBorder { index }]);
            w.terrain().unwrap().info().active_boundary
        };
        assert_eq!(switch(&mut w, &mut engine, 1), 0);
        assert_eq!(switch(&mut w, &mut engine, 0), 0);
        assert_eq!(switch(&mut w, &mut engine, 2), 2);
        assert_eq!(counts(&w), [8, 8]);
        assert_eq!(w.partition().unwrap().grid().0, [8, 8]);
        // The hero still sees from its cell; a far cell is shrouded.
        let shroud = w.shroud().unwrap();
        assert_eq!(shroud.status(2, [0, 0]), crate::shroud::Status::Clear);
        assert_eq!(shroud.status(2, [7, 7]), crate::shroud::Status::Shrouded);
    }

    #[test]
    fn closest_waypoint_matches_labels_without_case_and_keeps_the_first_tie() {
        let mut w = world(vec![], &[]);
        let waypoint = |x: f32, label: &str| Waypoint {
            position: [x, 0.0],
            name: String::new(),
            labels: [String::new(), label.into(), String::new()],
            links: vec![],
        };
        w.enable_waypoints(vec![
            waypoint(10.0, "center1"),
            waypoint(-10.0, "Center1"),
            waypoint(1.0, "Center2"),
        ]);
        let at = |label| w.closest_waypoint_on_path([0.0; 3], label);
        assert_eq!(at("CENTER1"), Some(0));
        assert_eq!(at("Center3"), None);
        assert_eq!(at(""), None);
    }

    /// TeamFactory::initTeam creates singletons inactive: the default teams
    /// (setDefaultTeam) and placed objects' teams activate, an unused one stays out of
    /// scripts' reach.
    #[test]
    fn singleton_teams_start_inactive() {
        let w = world(vec![], &[]);
        let active: Vec<bool> = w
            .teams
            .as_ref()
            .unwrap()
            .instances
            .iter()
            .map(|t| t.active)
            .collect();
        assert_eq!(active, [true, true, true, false]);
        let engine = w.scripts.as_ref().unwrap();
        assert_eq!(w.script_team(engine, "attackers"), Some(2));
        assert_eq!(w.script_team(engine, "reserve"), None);
    }

    /// ScriptConditions' player-area cache follows team entry/exit; Team's override
    /// takes precedence over the players' relationship in only one direction.
    #[test]
    fn player_units_in_area_refresh_and_team_relations_are_directed() {
        let mut w = world(
            vec![script(
                "in-zone",
                vec![Condition::PlayerHasUnitsInArea {
                    player: "<This Player>".into(),
                    area: "zone".into(),
                    outside: false,
                }],
                vec![
                    add(1),
                    Action::TeamSetOverrideRelationToTeam {
                        team: "attackers".into(),
                        other: "reserve".into(),
                        relation: crate::players::Relationship::Enemies,
                    },
                ],
            )],
            &[],
        );
        w.assign_team_instance(3, 3);
        w.teams.as_mut().unwrap().instances[3].active = true;
        w.step(|_| {});
        assert_eq!(counter(&w), 1);
        let (a, b) = (w.object(1).unwrap(), w.object(3).unwrap());
        assert!(w.hostile(a, b));
        assert!(w.allied(b, a));
        // Trigger exits inspect the previous position, so the first move keeps
        // the cached answer until the unit moves again from outside the area.
        w.set_position(1, [40.5, 40.5, 0.0]).unwrap();
        w.step(|_| {});
        assert_eq!(counter(&w), 2);
        w.set_position(1, [41.5, 40.5, 0.0]).unwrap();
        w.step(|_| {});
        w.step(|_| {});
        let outside = counter(&w);
        w.step(|_| {});
        assert_eq!(counter(&w), outside);
        // A non-AI member of the other team also counts when it enters.
        w.set_position(3, [5.5, 5.5, 0.0]).unwrap();
        w.step(|_| {});
        w.step(|_| {});
        assert!(counter(&w) > outside);
    }

    /// ScriptConditions' object-count cache keeps its answer until creation or death.
    #[test]
    fn object_count_conditions_cache_until_the_count_changes() {
        let rocks = Condition::PlayerHasObjects {
            player: "<This Player>".into(),
            comparison: crate::scripts::Comparison::GreaterEqual,
            count: 1,
            types: "Rock".into(),
        };
        let mut w = world(vec![script("rocks", vec![rocks], vec![add(1)])], &[]);
        w.step(|_| {});
        assert_eq!(counter(&w), 1);
        w.capture_object(3, 1000, 0);
        w.step(|_| {});
        w.step(|_| {});
        assert_eq!(
            counter(&w),
            3,
            "the capture changed no count: the answer stands"
        );
        w.queue_destroy(1);
        for _ in 0..3 {
            w.step(|_| {});
        }
        assert_eq!(
            counter(&w),
            4,
            "the frame after the destruction recounts: no rock left"
        );
    }

    /// Team::updateState: onIdle runs on every frame after the first the AI members are
    /// all idle; onDestroyed runs once when the living count changes to the threshold.
    #[test]
    fn team_idle_and_destroyed_hooks() {
        let hook = |name: &str, value| Script {
            subroutine: true,
            ..script(name, vec![Condition::True], vec![add(value)])
        };
        let mut w = world(vec![hook("idle", 1), hook("destroyed", 100)], &[]);
        let spec = &mut w.teams.as_mut().unwrap().specs[2];
        spec.on_idle = "idle".into();
        spec.on_destroyed = "destroyed".into();
        spec.destroyed_threshold = 0.5; // two members: fires at one
        w.step(|_| {});
        assert_eq!(counter(&w), 0, "the first idle frame only records it");
        w.step(|_| {});
        w.step(|_| {});
        assert_eq!(counter(&w), 2);
        set_state(&mut w, true);
        w.step(|_| {});
        assert_eq!(counter(&w), 2, "a moving member keeps the team busy");
        set_state(&mut w, false);
        w.step(|_| {});
        w.step(|_| {});
        assert_eq!(counter(&w), 3);
        w.queue_destroy(3);
        w.step(|_| {});
        w.step(|_| {});
        w.step(|_| {});
        assert_eq!(counter(&w), 106, "the rock's loss fires onDestroyed once");
    }

    /// Source-derived ScriptEngine in a Generals' Challenge: "ThePlayer" and
    /// "teamThePlayer" name the local player and its default team, and the skirmish
    /// enemy skips the human placeholder ThePlayer. Elsewhere ThePlayer is itself.
    #[test]
    fn a_challenge_reads_the_player_as_the_local_player() {
        let mut w = world(vec![], &[]);
        let engine = w.scripts.take().unwrap();
        let registry = Arc::make_mut(w.players.as_mut().unwrap());
        let mut dummy = registry.players[1].clone();
        dummy.id = 1002;
        dummy.name = "ThePlayer".into();
        dummy.key = "ThePlayer".into();
        dummy.kind = Kind::Human;
        registry.players.insert(1, dummy);
        registry.players[2].kind = Kind::Human;
        registry.local = Some(2);
        assert_eq!(w.script_player(0, "ThePlayer"), Some(1002));
        assert_eq!(w.skirmish_enemy(1000), Some(1002));
        assert_eq!(w.script_team(&engine, "teamThePlayer"), None);
        Arc::make_mut(w.players.as_mut().unwrap()).challenge = true;
        assert_eq!(w.script_player(0, "ThePlayer"), Some(2));
        assert_eq!(w.script_player(0, "<Local Player>"), Some(2));
        assert_eq!(w.skirmish_enemy(1000), Some(2));
        assert_eq!(w.script_team(&engine, "teamThePlayer"), Some(1));
    }
}
