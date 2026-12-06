//! AIPlayer::repairStructure and updateBridgeRepair: the structures a script names
//! (PLAYER_REPAIR_NAMED_STRUCTURE) are repaired one at a time by a found or newly
//! trained dozer, which goes home when the queue empties.
use super::*;

/// AIPlayer::MAX_STRUCTURES_TO_REPAIR.
const MAX_STRUCTURES_TO_REPAIR: usize = 2;

/// AIPlayer's repair queue and its dozer.
#[derive(Debug, Clone, Default, Serialize, serde::Deserialize)]
pub struct Repair {
    /// m_structuresToRepair.
    pub queue: Vec<u32>,
    pub dozer: Option<u32>,
    origin: [f32; 3],
    /// m_dozerQueuedForRepair and m_dozerIsRepairing.
    pub queued: bool,
    repairing: bool,
    /// m_bridgeTimer.
    timer: i32,
}

impl World {
    /// AIPlayer::repairStructure: a damaged structure with a body joins the queue
    /// once, while there is room.
    pub(in crate::objects) fn ai_repair_structure(&mut self, player: u32, structure: u32) {
        let Some(i) = self.ai_index(player) else {
            return;
        };
        let Some(o) = self.object(structure).filter(|o| o.has_body) else {
            return;
        };
        if self.damage_state(o) == body::BodyDamage::Pristine {
            return;
        }
        let repair = &mut self.ai(i).repair;
        if repair.queue.contains(&structure) || repair.queue.len() == MAX_STRUCTURES_TO_REPAIR {
            return;
        }
        repair.queue.push(structure);
    }
    /// The dozer has a build or repair task (DozerAIInterface::isAnyTaskPending).
    fn dozer_task_pending(&self, dozer: u32) -> bool {
        self.construction
            .as_ref()
            .and_then(|c| c.report.tasks.get(&dozer))
            .is_some_and(|t| t.stage != Stage::Idle || t.target != 0)
    }
    /// AIPlayer::updateBridgeRepair, once a second while anything is queued.
    pub(super) fn ai_update_repair(&mut self, i: usize) {
        if self.ai_ref(i).repair.queue.is_empty() {
            return;
        }
        let repair = &mut self.ai(i).repair;
        repair.timer -= 1;
        if repair.timer > 0 {
            return;
        }
        repair.timer = LOGICFRAMES_PER_SECOND;
        while let Some(&first) = self.ai_ref(i).repair.queue.first() {
            if self.object(first).is_some() {
                break;
            }
            self.ai(i).repair.queue.remove(0);
        }
        let Some(&structure) = self.ai_ref(i).repair.queue.first() else {
            return;
        };
        let o = self.object(structure).unwrap();
        let (at, pristine) = (
            o.position,
            self.damage_state(o) == body::BodyDamage::Pristine,
        );
        let Some(dozer) = self.ai_ref(i).repair.dozer else {
            self.ai(i).repair.repairing = false;
            if self.ai_ref(i).repair.queued {
                return;
            }
            if let Some(dozer) = self.ai_find_dozer(i, at) {
                let origin = self.object(dozer).unwrap().position;
                let repair = &mut self.ai(i).repair;
                (repair.dozer, repair.origin) = (Some(dozer), origin);
                self.repair_object(dozer, structure, CommandSource::Ai);
                self.ai(i).repair.repairing = true;
                return;
            }
            self.ai_queue_dozer(i);
            self.ai(i).repair.queued = true;
            return;
        };
        if self.object(dozer).is_none() {
            let repair = &mut self.ai(i).repair;
            (repair.dozer, repair.timer) = (None, 0);
            return;
        }
        if self.ai_ref(i).repair.repairing {
            if self.dozer_task_pending(dozer) {
                return;
            }
            if pristine {
                let repair = &mut self.ai(i).repair;
                repair.queue.remove(0);
                repair.repairing = false;
                if repair.queue.is_empty() {
                    // Home: the base center, else where the dozer was found.
                    let ai = self.ai_ref(i);
                    let home = if ai.build_list.is_empty() {
                        ai.repair.origin
                    } else {
                        [ai.base_center[0], ai.base_center[1], 0.0]
                    };
                    self.group_move_to_position(&[dozer], home, CommandSource::Ai);
                    return;
                }
            }
        }
        self.repair_object(dozer, structure, CommandSource::Ai);
        self.ai(i).repair.repairing = true;
    }
}
