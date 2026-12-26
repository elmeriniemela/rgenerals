//! AIPlayer's default-team economy work orders. Authored team instances and
//! selection are separate; these required single-unit orders never recruit slaves.
use super::*;

#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct Order {
    pub template: usize,
    pub factory: Option<u32>,
    pub gatherer: bool,
    pub completed: bool,
    pub started: u32,
    pub instance: Option<u32>,
    pub needed: i32,
    pub done: i32,
    pub required: bool,
    pub priority: bool,
    /// TeamInQueue::m_reinforcement and m_reinforcementID: one unit for an active team.
    pub reinforcement: bool,
    pub reinforcement_id: Option<u32>,
}

impl World {
    /// findFactory: first idle build-list factory, otherwise last busy if allowed.
    pub(in crate::objects) fn ai_find_factory(
        &self,
        i: usize,
        template: usize,
        busy_ok: bool,
    ) -> Option<u32> {
        let player = self.ai_ref(i).player;
        let c = self.construction.as_ref()?;
        let p = self.production.as_ref()?;
        let name = &self.templates[template].name;
        let mut busy = None;
        for e in &self.ai_ref(i).build_list {
            let Some(id) = e.object else { continue };
            let Some(o) = self.object(id) else { continue };
            if o.actor.player != player
                || o.conditions.constructing
                || o.sold
                || Self::effectively_dead(o)
                || self.site_under_construction(id)
                || !c.specs[o.template].allowed.contains(name)
                || !self.can_build_status(player, template)
                || !self.prerequisites_met(player, template)
            {
                continue;
            }
            let Some(q) = p.queues.get(&id) else { continue };
            if q.entries.is_empty() {
                return Some(id);
            }
            if busy_ok {
                busy = Some(id);
            }
        }
        busy
    }

    pub(in crate::objects) fn ai_start_training(&mut self, i: usize, k: usize) {
        let template = self.ai(i).build_queue[k].template;
        let Some(factory) =
            self.ai_find_factory(i, template, self.ai_ref(i).build_queue[k].priority)
        else {
            return;
        };
        let q = &self.production.as_ref().unwrap().queues[&factory];
        let count = q.entries.len();
        let id = q
            .entries
            .iter()
            .map(|e| e.id)
            .max()
            .unwrap_or(0)
            .wrapping_add(1);
        let name = self.templates[template].name.clone();
        self.queue_unit(factory, &name, id);
        if self.production.as_ref().unwrap().queues[&factory]
            .entries
            .len()
            > count
        {
            self.ai(i).build_queue[k].factory = Some(factory);
        }
    }

    fn ai_prepend_order(&mut self, i: usize, template: usize, gatherer: bool) {
        let started = self.tick;
        self.ai(i).build_queue.insert(
            0,
            Order {
                template,
                factory: None,
                gatherer,
                completed: false,
                started,
                instance: None,
                needed: 1,
                done: 0,
                required: true,
                priority: true,
                reinforcement: false,
                reinforcement_id: None,
            },
        );
        self.ai(i).team_delay = 0;
    }

    pub(super) fn ai_queue_dozer(&mut self, i: usize) {
        if self
            .ai_ref(i)
            .build_queue
            .iter()
            .any(|o| !o.gatherer && self.templates[o.template].is_kind_of("DOZER"))
        {
            return;
        }
        // Unit building is turned on for a moment, then restored.
        let player = self.ai_ref(i).player;
        let units = self.can_build_kind(player, false);
        self.set_can_build(player, None, Some(true));
        for t in 0..self.templates.len() {
            if self.templates[t].is_kind_of("DOZER") && self.ai_find_factory(i, t, true).is_some() {
                self.ai_prepend_order(i, t, false);
                self.ai_start_training(i, 0);
                break;
            }
        }
        self.set_can_build(player, None, Some(units));
    }

    /// Player::onUnitCreated: notifyOfObjectCreationOrDestruction, then
    /// AIPlayer::onUnitProduced for the first matching order.
    pub(in crate::objects) fn ai_unit_produced(&mut self, factory: u32, unit: u32) {
        self.object_count_changed = self.tick;
        let Some(o) = self.object(unit) else { return };
        let (player, template) = (o.actor.player, o.template);
        let Some(i) = self.ai_index(player) else {
            return;
        };
        // isEquivalentTo: an order for the Technical takes the chassis it built.
        let found = self.ai_ref(i).build_queue.iter().position(|o| {
            o.factory == Some(factory) && self.equivalent(template, o.template) && !o.completed
        });
        if let Some(k) = found {
            let gatherer = self.ai(i).build_queue[k].gatherer;
            self.ai(i).build_queue[k].done += 1;
            self.ai(i).build_queue[k].completed =
                self.ai_ref(i).build_queue[k].done >= self.ai_ref(i).build_queue[k].needed;
            self.ai(i).build_queue[k].factory = None;
            let team = self
                .players
                .as_ref()
                .unwrap()
                .player(player)
                .unwrap()
                .default_team;
            let index = self.index(unit).unwrap();
            self.join_team(index, team);
            if self.ai_ref(i).build_queue[k].reinforcement {
                self.ai(i).build_queue[k].reinforcement_id = Some(unit);
            }
            if let Some(instance) = self.ai_ref(i).build_queue[k].instance {
                self.assign_team_instance(unit, instance);
                self.team_produced_home(unit, instance);
            }
            if let Some(truck) = self.objects[index]
                .as_mut()
                .unwrap()
                .ai
                .as_mut()
                .and_then(Ai::truck_mut)
            {
                truck.force_wanting = gatherer;
                if gatherer {
                    for b in 0..self.ai_ref(i).build_list.len() {
                        let e = &self.ai_ref(i).build_list[b];
                        if e.gatherers
                            .is_some_and(|n| n > 0 && n > e.current_gatherers)
                            && let Some(center) = e.object.filter(|&id| self.object(id).is_some())
                        {
                            self.ai(i).build_list[b].current_gatherers += 1;
                            self.group_dock(&[unit], center);
                        }
                    }
                }
            }
        }
        if self.templates[template].is_kind_of("DOZER") {
            // A dozer trained for a repair takes it; otherwise base building
            // resumes at once.
            if self.ai_ref(i).repair.queued {
                let repair = &mut self.ai(i).repair;
                (repair.dozer, repair.queued) = (Some(unit), false);
            } else {
                self.ai(i).build_delay = 0;
                self.ai(i).structure_timer = 1;
            }
        }
        self.ai(i).team_delay = 0;
    }

    /// queueSupplyTruck: one outstanding gatherer, free first spawn sentinel,
    /// preferred-dock recount, loose-truck reassignment and the three-times cap.
    fn ai_queue_supply_truck(&mut self, i: usize) {
        if self.ai_ref(i).build_queue.iter().any(|o| o.gatherer) {
            return;
        }
        let player = self.ai_ref(i).player;
        let trucks: Vec<_> = self
            .objects()
            .filter(|o| {
                o.actor.player == player && self.templates[o.template].is_kind_of("HARVESTER")
            })
            .filter_map(|o| {
                let ai = o.ai.as_ref()?;
                let t = ai.truck()?;
                Some((
                    o.actor.id,
                    t.preferred_dock,
                    ai.ferrying_supplies(),
                    t.force_wanting,
                ))
            })
            .collect();
        for b in 0..self.ai_ref(i).build_list.len() {
            let e = self.ai_ref(i).build_list[b].clone();
            let Some(desired) = e.gatherers else { continue };
            if e.current_gatherers >= desired {
                if let Some(center) = e.object.and_then(|id| self.object(id)) {
                    let radius = SUPPLY_CENTER_CLOSE_DIST
                        + self.bounding_circle_radius(center.template).unwrap_or(0.0);
                    // The closest source wins before its cash/relationship checks;
                    // an empty or enemy nearest source must not fall through to another.
                    let closest = self
                        .objects()
                        .filter(|o| {
                            o.actor.player != player
                                && self.templates[o.template].is_kind_of("SUPPLY_SOURCE")
                        })
                        .filter_map(|o| {
                            let dx = o.position[0] - center.position[0];
                            let dy = o.position[1] - center.position[1];
                            let distance = (dx * dx + dy * dy).sqrt()
                                - self.bounding_circle_radius(o.template).unwrap_or(0.0);
                            let enemy = self.player_object_relationship(player, o)
                                == crate::players::Relationship::Enemies;
                            (distance <= radius).then_some((o.actor.id, enemy, distance))
                        })
                        .min_by(|a, b| a.2.total_cmp(&b.2));
                    let has_supplies = closest.is_some_and(|(id, enemy, _)| {
                        !enemy && self.hub.borrow().docks.get(&id).is_none_or(|d| d.boxes > 0)
                    });
                    if !has_supplies {
                        continue;
                    }
                    let center = center.actor.id;
                    self.ai_check_supply_center(i, b, center);
                    let mut count = 0;
                    for &(id, dock, ferrying, _) in &trucks {
                        if dock == center {
                            count += 1;
                            if !ferrying {
                                self.group_dock(&[id], center);
                            }
                        }
                    }
                    self.ai(i).build_list[b].current_gatherers = count;
                }
            } else {
                for &(id, dock, ferrying, forced) in &trucks {
                    if self.object(dock).is_none()
                        && (ferrying || forced)
                        && let Some(center) = e.object.filter(|&id| self.object(id).is_some())
                    {
                        self.ai(i).build_list[b].current_gatherers += 1;
                        self.group_dock(&[id], center);
                        return;
                    }
                }
                if trucks.len() as i32 >= desired * 3 {
                    continue;
                }
                // A supply truck turns unit building on for a moment, then restores it.
                let units = self.can_build_kind(player, false);
                self.set_can_build(player, None, Some(true));
                for t in 0..self.templates.len() {
                    if self.templates[t].is_kind_of("HARVESTER")
                        && let Some(factory) = self.ai_find_factory(i, t, false)
                    {
                        self.ai_prepend_order(i, t, true);
                        if e.current_gatherers == -1 {
                            self.ai(i).build_queue[0].factory = Some(factory);
                            self.ai(i).build_list[b].current_gatherers = 0;
                        } else {
                            self.ai_start_training(i, 0);
                        }
                        break;
                    }
                }
                self.set_can_build(player, None, Some(units));
            }
        }
    }

    pub(in crate::objects) fn pump_team_orders(&mut self, i: usize) {
        self.ai_queue_supply_truck(i);
        let player = self.ai_ref(i).player;
        for k in 0..self.ai_ref(i).build_queue.len() {
            if self.ai_ref(i).build_queue[k].completed {
                continue;
            }
            if self.ai_ref(i).build_queue[k].factory.is_none() {
                self.recruit_for_order(i, k);
                if !self.ai_ref(i).build_queue[k].completed {
                    self.ai_start_training(i, k);
                }
            } else {
                let factory = self.ai_ref(i).build_queue[k].factory.unwrap();
                if self
                    .object(factory)
                    .is_none_or(|o| o.actor.player != player)
                {
                    self.ai(i).build_queue[k].factory = None;
                }
            }
        }
    }
    pub(super) fn ai_update_economy(&mut self, i: usize) {
        self.check_authored_teams(i);
        // checkReadyTeams precedes checkQueuedTeams. These teams are already-active
        // default teams; readiness only releases their bookkeeping, with no OnCreate.
        let player = self.ai_ref(i).player;
        let all_idle = self
            .objects()
            .filter(|o| o.actor.player == player)
            .all(|o| o.ai.as_ref().is_none_or(|a| a.state() == Some(ai::AI_IDLE)));
        let now = self.tick;
        self.ai(i).ready_queue.retain(|o| {
            o.instance.is_some() || (!all_idle && o.started.saturating_add(1800) >= now)
        });
        let mut k = 0;
        while k < self.ai_ref(i).build_queue.len() {
            if self.ai_ref(i).build_queue[k].instance.is_none()
                && self.ai_ref(i).build_queue[k].completed
            {
                let o = self.ai(i).build_queue.remove(k);
                self.ai(i).ready_queue.insert(0, o);
            } else {
                k += 1;
            }
        }
        if !self.can_build_kind(self.ai_ref(i).player, false) {
            return;
        }
        self.team_production_timer(i);
        self.ai(i).team_delay -= 1;
        if self.ai_ref(i).team_delay > 0 {
            return;
        }
        self.pump_team_orders(i);
        if self.ai_ref(i).team_ready && self.select_authored_team(i) {
            self.pump_team_orders(i);
        }
        // AISkirmishPlayer::doTeamBuilding checks again in two seconds, AIPlayer's in five.
        self.ai(i).team_delay = if self.ai_ref(i).mission { 150 } else { 60 };
    }
}

#[cfg(test)]
mod tests;
