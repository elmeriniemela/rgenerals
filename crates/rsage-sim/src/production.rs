//! Original ProductionUpdate queue state and the SupplyCenterProductionExitUpdate
//! data. Asset lookup belongs to hosts; see docs/PRODUCTION.md.
use serde::Serialize;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Host-extracted module data of one producer template. Only producers without
/// door animations and with a supply-center style exit are representable.
#[derive(Debug, Clone, Serialize)]
pub struct Spec {
    /// ProductionUpdateModuleData::m_maxQueueEntries.
    pub max_queue: u32,
    /// QuantityModifier: produced template name -> objects per queue entry.
    pub quantity: Vec<(String, i32)>,
    /// ConstructionCompleteDuration in frames.
    pub complete_frames: u32,
    /// SupplyCenterProductionExitUpdate UnitCreatePoint / NaturalRallyPoint (model space).
    pub create_point: [f32; 3],
    pub natural_rally: [f32; 3],
}

/// ProductionEntry for a unit.
#[derive(Debug, Clone, Serialize)]
pub struct Entry {
    pub id: u32,
    pub template: usize,
    pub percent: f32,
    pub frames: i32,
    pub total: i32,
    pub produced: i32,
}
impl Entry {
    pub fn remaining(&self) -> i32 {
        self.total - self.produced
    }
}

/// One ProductionUpdate's queue.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Queue {
    pub entries: Vec<Entry>,
    /// m_constructionCompleteFrame (zero when not in the state).
    pub complete_frame: u32,
}
#[derive(Debug, Clone)]
pub struct System {
    pub specs: Arc<[Option<Spec>]>,
    /// Producer object -> its queue.
    pub queues: BTreeMap<u32, Queue>,
}
impl System {
    pub fn hash_state(&self, crc: &mut rsage_compat::checksum::Crc) {
        crc.update(b"production-v1");
        let mut word = |v: u32| crc.update(&v.to_le_bytes());
        word(self.queues.len() as u32);
        for (&id, q) in &self.queues {
            word(id);
            word(q.complete_frame);
            word(q.entries.len() as u32);
            for e in &q.entries {
                for v in [
                    e.id,
                    e.template as u32,
                    e.percent.to_bits(),
                    e.frames as u32,
                    e.total as u32,
                    e.produced as u32,
                ] {
                    word(v);
                }
            }
        }
    }
}
