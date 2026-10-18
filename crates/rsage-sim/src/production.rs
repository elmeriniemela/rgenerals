//! Original ProductionUpdate queue state and the SupplyCenterProductionExitUpdate
//! data. Asset lookup belongs to hosts; see docs/PRODUCTION.md.
use serde::Serialize;
use std::collections::BTreeMap;
use std::sync::Arc;

/// The ported ExitInterface implementations.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub enum Exit {
    /// SupplyCenterProductionExitUpdate.
    SupplyCenter,
    /// DefaultProductionExitUpdate.
    Default,
    /// ParkingPlaceBehavior's helipad: the HeliPark01 bone (model-space position and
    /// Z rotation). Runway parking spaces are not ported.
    Helipad([f32; 3], f32),
    /// No exit module: the producer only researches upgrades.
    None,
}

/// ProductionUpdateModuleData door timing (NumDoorAnimations = 1), in frames.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Doors {
    pub opening: u32,
    pub wait_open: u32,
    pub closing: u32,
}

/// Host-extracted module data of one producer template. Producers with several door
/// animations or any other exit module are not representable.
#[derive(Debug, Clone, Serialize)]
pub struct Spec {
    pub exit: Exit,
    pub doors: Option<Doors>,
    /// ProductionUpdateModuleData::m_maxQueueEntries.
    pub max_queue: u32,
    /// QuantityModifier: produced template name -> objects per queue entry.
    pub quantity: Vec<(String, i32)>,
    /// ConstructionCompleteDuration in frames.
    pub complete_frames: u32,
    /// SupplyCenterProductionExitUpdate UnitCreatePoint / NaturalRallyPoint (model space).
    pub create_point: [f32; 3],
    pub natural_rally: [f32; 3],
    /// Upgrades the producer's command set offers (`PLAYER_UPGRADE`/`OBJECT_UPGRADE`).
    pub upgrades: Vec<String>,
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
    /// `PRODUCTION_UPGRADE` entries research this upgrade instead of making a unit.
    pub upgrade: Option<String>,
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
    /// DoorInfo of DOOR_1: frames the door opened, started waiting open, started closing.
    pub door: [u32; 3],
    /// The exit interface's rally point (setRallyPoint), if set.
    pub rally: Option<[f32; 3]>,
}
#[derive(Debug, Clone)]
pub struct System {
    pub specs: Arc<[Option<Spec>]>,
    /// Producer object -> its queue.
    pub queues: BTreeMap<u32, Queue>,
    /// Surfaces of BasicHumanLocomotor, which `doSetRallyPoint` checks paths with.
    pub rally_surfaces: u32,
}
impl System {
    pub fn hash_state(&self, crc: &mut rsage_compat::checksum::Crc) {
        crc.update(b"production-v1");
        let mut word = |v: u32| crc.update(&v.to_le_bytes());
        word(self.queues.len() as u32);
        for (&id, q) in &self.queues {
            word(id);
            word(q.complete_frame);
            q.door.iter().for_each(|&f| word(f));
            if let Some(r) = q.rally {
                word(1);
                r.iter().for_each(|v| word(v.to_bits()));
            }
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
                if let Some(name) = &e.upgrade {
                    name.bytes().for_each(|b| word(u32::from(b)));
                }
            }
        }
    }
}
