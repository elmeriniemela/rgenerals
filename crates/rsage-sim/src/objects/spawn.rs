//! SpawnBehavior's detached, free-willed one-shot mode. The original polls every
//! 15 frames, including while constructing, sold or dormant. No respawning/slaves.
use super::*;

#[derive(Debug, Clone, Default, Serialize)]
pub(super) struct State {
    next_check: u32,
    spawned: Option<u32>,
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
