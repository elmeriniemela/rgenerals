//! `RebuildHoleExposeDie` and `RebuildHoleBehavior`: a dead GLA structure leaves a hole
//! that sends a Worker to rebuild it. See docs/CONSTRUCTION.md.
use super::*;

/// `RebuildHoleBehavior`'s runtime fields.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub(super) struct Hole {
    /// The structure's template and `m_spawnerObjectID`.
    pub rebuild: Option<String>,
    pub spawner: u32,
    pub worker: u32,
    pub reconstructing: u32,
    pub wait: u32,
}

impl World {
    /// OBJECT_STATUS_UNSELECTABLE.
    pub fn unselectable(&self, id: u32) -> bool {
        self.object(id).is_some_and(|o| o.unselectable)
    }
    /// `Object::isSelectable`: ALWAYS_SELECTABLE, else `m_isSelectable` (the
    /// template's SELECTABLE or a map's objectSelectable) while not UNSELECTABLE or dead.
    pub fn selectable(&self, id: u32) -> bool {
        self.object(id).is_some_and(|o| {
            self.templates[o.template].is_kind_of("ALWAYS_SELECTABLE")
                || (o.selectable && !o.unselectable && !Self::effectively_dead(o))
        })
    }
    /// `Object::setSelectable`.
    pub fn set_selectable(&mut self, id: u32, selectable: bool) {
        if let Some(index) = self.index(id) {
            self.objects[index].as_mut().unwrap().selectable = selectable;
        }
    }
    /// `RebuildHoleExposeDie::onDie`: no hole for the neutral player, a dead player
    /// (`isPlayerActive`; Player::killPlayer marks it dead before killing its teams)
    /// or a structure under construction.
    pub(super) fn expose_rebuild_hole(&mut self, index: usize, hole: &str, max_health: f32) {
        let o = self.objects[index].as_ref().unwrap();
        let (id, player, position, angle, template) =
            (o.actor.id, o.actor.player, o.position, o.angle, o.template);
        if player >= MAP_PLAYER_BASE
            || self.dead_players.contains(&player)
            || self.under_construction_site(id)
        {
            return;
        }
        let name = self.templates[template].name.clone();
        let Some(hole_id) = self.new_payload_object(hole, player, position, angle) else {
            self.boundary(id, "rebuild: hole template unavailable");
            return;
        };
        let team = self.objects[index].as_ref().unwrap().team_instance;
        let h = self.index(hole_id).unwrap();
        let delay = self.objects[h]
            .as_ref()
            .unwrap()
            .modules
            .iter()
            .find_map(|m| match m {
                ModuleData::RebuildHole { delay, .. } => Some(*delay),
                _ => None,
            });
        let o = self.objects[h].as_mut().unwrap();
        o.team_instance = team;
        o.max_health = max_health;
        o.actor.health = max_health;
        o.hole = Some(Hole {
            rebuild: Some(name),
            spawner: id,
            wait: delay.unwrap_or(0),
            ..Default::default()
        });
        // TransferAttackers (default Yes): attackers of the structure attack the hole.
        self.transfer_attack(id, hole_id);
    }
    /// `RebuildHoleBehavior::getSpawnerID`: the hole that replaced this dead structure.
    pub(super) fn hole_of_spawner(&self, spawner: u32) -> Option<u32> {
        self.objects()
            .find(|o| o.hole.as_ref().is_some_and(|h| h.spawner == spawner))
            .map(|o| o.actor.id)
    }
    /// `RebuildHoleBehavior::update`.
    pub(super) fn update_rebuild_hole(&mut self, index: usize, slot: usize) -> u32 {
        let o = self.objects[index].as_ref().unwrap();
        let ModuleData::RebuildHole {
            worker: worker_name,
            delay,
            regen,
            ..
        } = o.modules[slot].clone()
        else {
            return SLEEP_FOREVER;
        };
        let (id, player, position, angle, health, maximum) = (
            o.actor.id,
            o.actor.player,
            o.position,
            o.angle,
            o.actor.health,
            o.max_health,
        );
        let team = o.team_instance;
        let Some(mut hole) = o.hole.clone() else {
            return SLEEP_NONE;
        };
        // newWorkerRespawnProcess: a dead worker or structure starts the wait again.
        if hole.worker != 0 && self.object(hole.worker).is_none() {
            hole.worker = 0;
            hole.wait = delay;
        }
        if hole.reconstructing != 0 && self.object(hole.reconstructing).is_none() {
            if hole.worker != 0 {
                self.queue_destroy(hole.worker);
            }
            hole.worker = 0;
            hole.wait = delay;
            hole.reconstructing = 0;
        }
        if hole.worker == 0 && hole.wait > 0 {
            hole.wait -= 1;
            if hole.wait == 0 {
                self.spawn_hole_worker(&mut hole, &worker_name, player, position, angle, team);
            }
        }
        if health < maximum {
            self.heal_object(index, regen / 30.0 * maximum, id);
        }
        let done = hole.reconstructing != 0 && !self.under_construction_site(hole.reconstructing);
        if done && self.object(hole.reconstructing).is_some() {
            if hole.worker != 0 {
                self.queue_destroy(hole.worker);
            }
            self.queue_destroy(id);
        }
        self.objects[index].as_mut().unwrap().hole = Some(hole);
        SLEEP_NONE
    }
    fn spawn_hole_worker(
        &mut self,
        hole: &mut Hole,
        worker: &str,
        player: u32,
        position: [f32; 3],
        angle: f32,
        team: Option<u32>,
    ) {
        let Some(id) = self.new_payload_object(worker, player, position, angle) else {
            return;
        };
        hole.worker = id;
        let w = self.index(id).unwrap();
        let o = self.objects[w].as_mut().unwrap();
        o.team_instance = team;
        o.unselectable = true;
        if hole.reconstructing != 0 {
            self.resume_construction(id, hole.reconstructing, CommandSource::Ai);
            return;
        }
        let Some(rebuild) = hole.rebuild.clone() else {
            return;
        };
        let Some(site) = self.construct_with(id, &rebuild, position, angle, true) else {
            return;
        };
        hole.reconstructing = site;
        let index = self.index(site).unwrap();
        let o = self.objects[index].as_mut().unwrap();
        o.team_instance = team;
        // OBJECT_STATUS_RECONSTRUCTING: a one-shot spawner does not spawn again.
        let spawners: Vec<usize> = self.objects[index]
            .as_ref()
            .unwrap()
            .modules
            .iter()
            .enumerate()
            .filter(|(_, m)| matches!(m, ModuleData::Spawner { data, .. } if data.one_shot))
            .map(|(slot, _)| slot)
            .collect();
        for slot in spawners {
            self.stop_spawning(index, slot);
        }
    }
}
