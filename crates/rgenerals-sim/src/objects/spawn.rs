//! SpawnBehavior's detached, free-willed one-shot mode. The original polls every
//! 15 frames, including while constructing, sold or dormant. No respawning/slaves.
use super::*;

#[derive(Debug, Clone, Default, Serialize, serde::Deserialize)]
pub(super) struct State {
    next_check: u32,
    spawned: Option<u32>,
    /// SpawnBehavior: `m_replacementTimes`, `m_spawnIDs`, the template cursor and the
    /// one-shot countdown.
    inited: bool,
    stopped: bool,
    replacements: Vec<u32>,
    members: Vec<u32>,
    next_template: usize,
    one_shot_left: u32,
    /// `m_initialBurstCountdown`: members still to leave by the producer's door.
    #[serde(default)]
    burst_left: u32,
}

impl State {
    /// `m_spawnIDs`, in spawn order.
    pub(super) fn members(&self) -> &[u32] {
        &self.members
    }
}

/// `SpawnBehaviorModuleData`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SpawnData {
    pub number: u32,
    pub replace_delay: u32,
    pub templates: Vec<String>,
    pub one_shot: bool,
    pub require_spawner: bool,
    pub free_will: bool,
    pub aggregate: bool,
    pub initial_burst: u32,
    /// ExitByBudding: members bud from the member nearest the spawner.
    #[serde(default)]
    pub budding: bool,
    /// The spawner's QueueProductionExitUpdate.
    #[serde(default)]
    pub queue: Option<crate::production::QueueExit>,
}

impl World {
    pub(super) fn update_one_shot_spawn(&mut self, index: usize, slot: usize) -> u32 {
        let ModuleData::OneShotSpawn { unit, .. } =
            self.objects[index].as_ref().unwrap().modules[slot].clone()
        else {
            unreachable!()
        };
        let under_construction = self
            .construction
            .as_ref()
            .and_then(|c| {
                c.report
                    .sites
                    .get(&self.objects[index].as_ref().unwrap().actor.id)
            })
            .is_some_and(|s| s.under_construction);
        let o = self.objects[index].as_mut().unwrap();
        let state = o.spawn_states.entry(slot).or_default();
        if self.tick < state.next_check {
            return SLEEP_NONE;
        }
        state.next_check = self.tick + 15;
        // replacementTimes contains 0 (listIndex); compare strictly greater.
        if state.spawned.is_some()
            || self.tick == 0
            || under_construction
            || o.sold
            || o.actor.health <= 0.0
        {
            return SLEEP_NONE;
        }
        let (id, player) = (o.actor.id, o.actor.player);
        let neutral = self
            .players
            .as_ref()
            .map_or(player >= MAP_PLAYER_BASE, |r| {
                r.player(player)
                    .is_none_or(|p| p.name.is_empty() || p.name == "PlyrCivilian")
            });
        if neutral {
            return SLEEP_NONE;
        }
        let Some(spec) = self
            .production
            .as_ref()
            .and_then(|p| p.specs[self.objects[index].as_ref().unwrap().template].clone())
        else {
            self.boundary(id, "spawn: exit setup unavailable");
            return SLEEP_NONE;
        };
        if spec.exit != crate::production::Exit::SupplyCenter {
            self.boundary(id, "spawn: only the supply center exit is ported");
            return SLEEP_NONE;
        }
        let Some(template) = self.templates.iter().position(|t| t.name == unit) else {
            self.boundary(id, "spawn: template unavailable");
            return SLEEP_NONE;
        };
        let spawned = self.exit_unit_notified(id, template, &spec, 0, true);
        self.objects[index]
            .as_mut()
            .unwrap()
            .spawn_states
            .get_mut(&slot)
            .unwrap()
            .spawned = spawned;
        SLEEP_NONE
    }
}

impl World {
    /// SpawnBehavior::onDie: detached free-willed children survive and lose producer.
    pub(super) fn orphan_one_shot_spawns(&mut self, index: usize) {
        let children: Vec<_> = self.objects[index]
            .as_ref()
            .unwrap()
            .spawn_states
            .values()
            .filter_map(|s| s.spawned)
            .collect();
        for id in children {
            if let Some(index) = self.index(id) {
                self.objects[index].as_mut().unwrap().producer = 0;
            }
        }
    }
}

impl World {
    /// `SpawnBehavior::update`, then a budding spawner's own
    /// `QueueProductionExitUpdate::update`: a free exit clears its delay, otherwise
    /// the delay counts down.
    pub(super) fn update_spawner(&mut self, index: usize, slot: usize) -> u32 {
        let sleep = self.update_spawn_behavior(index, slot);
        if let Some((id, queue)) = self.budding_exit(index, slot)
            && self.production.is_some()
        {
            let q = self.exit_queue(id);
            if super::production::queue_free(q, queue) {
                q.exit_delay = 0;
            } else {
                q.exit_delay = q.exit_delay.saturating_sub(1);
            }
        }
        sleep
    }
    /// A spawner's QueueProductionExitUpdate state, kept with the production queues.
    fn exit_queue(&mut self, id: u32) -> &mut crate::production::Queue {
        let system = self.production.as_mut().expect("production system");
        system.queues.entry(id).or_default()
    }
    /// A budding spawner's QueueProductionExitUpdate.
    fn budding_exit(
        &self,
        index: usize,
        slot: usize,
    ) -> Option<(u32, crate::production::QueueExit)> {
        let o = self.objects.get(index)?.as_ref()?;
        let ModuleData::Spawner { data, .. } = &o.modules[slot] else {
            return None;
        };
        Some((o.actor.id, data.queue.filter(|_| data.budding)?))
    }
    /// `SpawnBehavior::update`: every 15 frames, one spawn per due replacement time.
    fn update_spawn_behavior(&mut self, index: usize, slot: usize) -> u32 {
        let now = self.tick;
        let o = self.objects[index].as_ref().unwrap();
        let ModuleData::Spawner { data, .. } = o.modules[slot].clone() else {
            unreachable!()
        };
        let id = o.actor.id;
        let produced = o.producer != 0;
        let under_construction = self.under_construction_site(id);
        let neutral = o.actor.player >= MAP_PLAYER_BASE;
        let o = self.objects[index].as_mut().unwrap();
        let state = o.spawn_states.entry(slot).or_default();
        if !state.inited {
            state.inited = true;
            state.one_shot_left = data.number;
            state.burst_left = data.initial_burst;
            state.replacements = (0..data.number)
                .map(|i| {
                    if data.initial_burst > 0 {
                        u32::from(produced)
                    } else {
                        i
                    }
                })
                .collect();
        }
        if data.aggregate {
            self.aggregate_spawn_states(index, slot, data.number);
        }
        let o = self.objects[index].as_mut().unwrap();
        let state = o.spawn_states.entry(slot).or_default();
        if now < state.next_check {
            return SLEEP_NONE;
        }
        state.next_check = now + 15;
        if state.stopped || under_construction || o.sold || o.actor.health <= 0.0 || neutral {
            return SLEEP_NONE;
        }
        let due: Vec<u32> = state
            .replacements
            .iter()
            .copied()
            .filter(|&r| now > r)
            .collect();
        for replacement in due {
            if self.create_spawn(index, slot, &data) {
                let state = self.spawn_state(index, slot);
                if let Some(at) = state.replacements.iter().position(|&r| r == replacement) {
                    state.replacements.remove(at);
                }
            }
        }
        let state = self.spawn_state(index, slot);
        if data.one_shot && state.one_shot_left == 0 {
            state.stopped = true;
        }
        SLEEP_NONE
    }
    /// `SpawnBehavior::stopSpawning`.
    pub(super) fn stop_spawning(&mut self, index: usize, slot: usize) {
        self.spawn_state(index, slot).stopped = true;
    }
    fn spawn_state(&mut self, index: usize, slot: usize) -> &mut State {
        self.objects[index]
            .as_mut()
            .unwrap()
            .spawn_states
            .entry(slot)
            .or_default()
    }
    /// `SpawnBehavior::createSpawn` through the parent's exit: a SpawnPoint exit's
    /// first free bone (held there), a Default or SupplyCenter exit, and otherwise
    /// (no exit module) a ring around the parent.
    fn create_spawn(&mut self, index: usize, slot: usize, data: &SpawnData) -> bool {
        let o = self.objects[index].as_ref().unwrap();
        let (id, player, template, center) = (o.actor.id, o.actor.player, o.template, o.position);
        let angle = o.angle;
        // A world without movement (the factory census) creates nothing.
        if !self.movement_enabled {
            return false;
        }
        let cursor = o.spawn_states.get(&slot).map_or(0, |s| s.next_template);
        let Some(name) = data.templates.get(cursor % data.templates.len().max(1)) else {
            return false;
        };
        let Some(unit) = self.templates.iter().position(|t| t.name == *name) else {
            self.boundary(id, "spawn: template unavailable");
            return false;
        };
        let spec = self
            .production
            .as_ref()
            .and_then(|p| p.specs[template].clone());
        if data.budding
            && let Some(queue) = data.queue
        {
            return self.create_budding_spawn(index, slot, data, unit, queue);
        }
        let spawned = match spec {
            Some(crate::production::Spec {
                exit: crate::production::Exit::SpawnPoint(points),
                ..
            }) => {
                let Some(spot) = self.reserve_spawn_point(index, points.len()) else {
                    return false;
                };
                let (bone, bone_angle) = points[spot];
                let mut at = crate::supply::to_world(center, angle, bone);
                at[2] = self.ground_height(at[0], at[1]);
                let spawned = self.new_payload_object(name, player, at, angle + bone_angle);
                if let Some(c) = spawned.and_then(|s| self.index(s)) {
                    // "You are stuck here, little man": DISABLED_HELD.
                    self.objects[c].as_mut().unwrap().held = true;
                    self.objects[index].as_mut().unwrap().spawn_point_occupiers[spot] =
                        spawned.unwrap();
                }
                spawned
            }
            Some(spec)
                if matches!(
                    spec.exit,
                    crate::production::Exit::SupplyCenter | crate::production::Exit::Default
                ) =>
            {
                self.exit_unit_notified(id, unit, &spec, 0, true)
            }
            _ => {
                let major = self
                    .retained
                    .geometries
                    .get(template)
                    .map_or(10.0, |g| g.major);
                let step = cursor as f32 * std::f32::consts::TAU / data.number.max(1) as f32;
                let (x, y) = (
                    center[0] + rgenerals_compat::numeric::cos(step) * (major + 15.0),
                    center[1] + rgenerals_compat::numeric::sin(step) * (major + 15.0),
                );
                let z = self.ground_height(x, y);
                self.new_payload_object(name, player, [x, y, z], step)
            }
        };
        let Some(spawned) = spawned else {
            return false;
        };
        self.adopt_spawn(index, slot, data, spawned);
        true
    }
    /// createSpawn's bookkeeping: the producer, onEnslave, `m_spawnIDs`, the template
    /// cursor and the one-shot countdown.
    fn adopt_spawn(&mut self, index: usize, slot: usize, data: &SpawnData, spawned: u32) {
        let id = self.objects[index].as_ref().unwrap().actor.id;
        if let Some(c) = self.index(spawned) {
            let child = self.objects[c].as_mut().unwrap();
            child.producer = id;
            // SlavedUpdateInterface::onEnslave.
            if !data.free_will {
                self.enslave(spawned, id);
            }
        }
        let state = self.spawn_state(index, slot);
        state.members.push(spawned);
        state.next_template += 1;
        if data.one_shot {
            state.one_shot_left = state.one_shot_left.saturating_sub(1);
        }
    }
    /// createSpawn with ExitByBudding (the Angry Mob nexus): only while the nexus's
    /// QueueProductionExitUpdate is free. During the InitialBurst a nexus produced
    /// by a structure sends the member out of that structure's door; otherwise
    /// `exitObjectByBudding` puts it on the member nearest the nexus (2D), or on the
    /// nexus without one, has it move off that spot, and restarts the ExitDelay.
    fn create_budding_spawn(
        &mut self,
        index: usize,
        slot: usize,
        data: &SpawnData,
        unit: usize,
        queue: crate::production::QueueExit,
    ) -> bool {
        let o = self.objects[index].as_ref().unwrap();
        let (id, player, center, angle, producer) =
            (o.actor.id, o.actor.player, o.position, o.angle, o.producer);
        if self.production.is_none() {
            self.boundary(id, "spawn: exit setup unavailable");
            return false;
        }
        if !super::production::queue_free(self.exit_queue(id), queue) {
            return false;
        }
        let burst_left = self.spawn_state(index, slot).burst_left;
        let barracks = (burst_left > 0)
            .then(|| self.object(producer))
            .flatten()
            .filter(|b| self.templates[b.template].is_kind_of("STRUCTURE"))
            .map(|b| (b.actor.id, b.template))
            .and_then(|(b, t)| Some((b, self.production.as_ref()?.specs[t].clone()?)))
            .filter(|(_, spec)| {
                !matches!(
                    spec.exit,
                    crate::production::Exit::None | crate::production::Exit::Parking(_)
                )
            });
        if let Some((barracks, spec)) = barracks {
            // The barracks exits him, but he thinks it was the nexus.
            let Some(spawned) = self.exit_unit_notified(barracks, unit, &spec, 0, true) else {
                return false;
            };
            self.adopt_spawn(index, slot, data, spawned);
            self.spawn_state(index, slot).burst_left -= 1;
            return true;
        }
        let members = self.spawn_state(index, slot).members.clone();
        let host = members
            .iter()
            .filter_map(|&m| {
                let p = self.object(m)?.position;
                let d = (p[0] - center[0]).powi(2) + (p[1] - center[1]).powi(2);
                Some((m, d))
            })
            .fold(None, |best: Option<(u32, f32)>, (m, d)| match best {
                Some((_, b)) if b <= d => best,
                _ if d < 999_999.9 => Some((m, d)),
                _ => best,
            })
            .and_then(|(m, _)| self.object(m))
            .map(|h| (h.position, h.angle, Self::object_layer(h)));
        let (at, yaw, layer) = match host {
            Some(h) => (h.0, h.1, Some(h.2)),
            None => (center, angle, None),
        };
        let name = self.templates[unit].name.clone();
        let Some(spawned) = self.new_payload_object(&name, player, at, yaw) else {
            return false;
        };
        // The bud takes its host's layer (a member on a bridge deck).
        if let (Some(layer), Some(si)) = (layer, self.index(spawned)) {
            self.set_object_layer(si, layer);
        }
        self.adopt_spawn(index, slot, data, spawned);
        // "This causes the formation to break like billiard balls."
        self.group_move_to_position(&[spawned], at, CommandSource::Ai);
        let q = self.exit_queue(id);
        q.exit_delay = queue.delay;
        if q.bursts_used < queue.initial_burst {
            q.bursts_used += 1;
        }
        true
    }
    /// `SpawnPointProductionExitUpdate::reserveDoorForExit`: forget occupiers that no
    /// longer exist, then the first free spawn point (`exitObjectViaDoor` takes the
    /// same one).
    fn reserve_spawn_point(&mut self, index: usize, count: usize) -> Option<usize> {
        let mut occupiers =
            std::mem::take(&mut self.objects[index].as_mut().unwrap().spawn_point_occupiers);
        occupiers.resize(count, 0);
        for o in &mut occupiers {
            if *o != 0 && self.object(*o).is_none() {
                *o = 0;
            }
        }
        let free = occupiers.iter().position(|&o| o == 0);
        self.objects[index].as_mut().unwrap().spawn_point_occupiers = occupiers;
        free
    }
    /// `SpawnBehavior::onSpawnDeath`, called for the dying object's producer.
    pub(super) fn spawn_member_died(&mut self, index: usize) {
        let o = self.objects[index].as_ref().unwrap();
        let (id, parent) = (o.actor.id, o.producer);
        if parent == 0 {
            return;
        }
        let now = self.tick;
        let Some(p) = self.index(parent) else {
            return;
        };
        let slots: Vec<usize> = self.objects[p]
            .as_ref()
            .unwrap()
            .modules
            .iter()
            .enumerate()
            .filter(|(_, m)| matches!(m, ModuleData::Spawner { .. }))
            .map(|(slot, _)| slot)
            .collect();
        for slot in slots {
            let ModuleData::Spawner { data, .. } =
                self.objects[p].as_ref().unwrap().modules[slot].clone()
            else {
                continue;
            };
            let state = self.spawn_state(p, slot);
            let Some(at) = state.members.iter().position(|&m| m == id) else {
                continue;
            };
            state.members.remove(at);
            state.replacements.push(now + data.replace_delay);
            // AggregateHealth: "I'm dead without my spawn".
            if state.members.is_empty() && data.aggregate {
                self.queue_destroy(parent);
            }
        }
    }
    /// `SpawnBehavior::onDie`: members lose their producer; those requiring it die too.
    pub(super) fn spawner_died(&mut self, index: usize) {
        let o = self.objects[index].as_ref().unwrap();
        let spawners: Vec<(usize, bool)> = o
            .modules
            .iter()
            .enumerate()
            .filter_map(|(slot, m)| match m {
                ModuleData::Spawner { data, .. } => Some((slot, data.require_spawner)),
                _ => None,
            })
            .collect();
        for (slot, require) in spawners {
            let members = self.spawn_state(index, slot).members.clone();
            for member in members {
                if let Some(c) = self.index(member) {
                    // SlavedUpdateInterface::onSlaverDie.
                    self.free_mob_member(c);
                    self.objects[c].as_mut().unwrap().producer = 0;
                    if require {
                        self.kill_object(member);
                    }
                }
            }
        }
    }
}
